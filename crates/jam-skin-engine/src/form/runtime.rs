//! Zeittakt der Oberfläche (`skin-script-runtime.md` v0.5 §2.2, Testversion T6):
//! `LogicalOperatorTimer`, `LogicalOperatorDelayer` und `Animator` laufen auf einer gemeinsamen
//! Uhr (Millisekunden seit dem Laden, [`Form::advance_clock`]). Außerdem `OnResize`.

use std::collections::HashMap;

use super::{Form, NodeKind};
use crate::expr::ExprValue;
use crate::props;
use crate::providers::{ProviderState, SkinProvider};
use crate::script::{HostKind, HostRef, Obj, Value};

/// Vorgabe für `Interval` eines Timers/Verzögerers ohne Angabe (wie Delphi `TTimer`)
/// [UNBESTÄTIGT, Rückfrage 136].
pub const DEFAULT_INTERVAL_MS: u64 = 1000;
/// Höchstens so viele Timer-Aufrufe je Timer und Takt (nach langer Pause kein Nachholen).
const MAX_CATCH_UP: usize = 4;

/// Zustand eines Verzögerers.
#[derive(Debug, Clone, PartialEq)]
struct Delay {
    /// zuletzt gesehener Eingang
    input: ExprValue,
    /// Zeitpunkt der letzten Änderung des Eingangs
    changed_at: u64,
    /// gemeldeter Wert
    output: ExprValue,
}

/// Zustand des Zeittakts eines Formulars.
#[derive(Debug, Clone, Default)]
pub(super) struct Runtime {
    /// Uhr in ms seit dem Laden.
    clock: u64,
    /// Nächster Aufruf je laufendem Timer (Name klein).
    timers: HashMap<String, u64>,
    /// Verzögerer (Name klein).
    delays: HashMap<String, Delay>,
    /// Zuletzt gezeigtes Bild je Animator (Knoten).
    frames: HashMap<usize, u32>,
    /// Größe je Knoten beim letzten Layout (für `OnResize`).
    sizes: Vec<Option<(i32, i32)>>,
    /// `OnResize` läuft gerade (keine Rekursion).
    in_resize: bool,
}

/// Ganzzahl bzw. Wahrheitswert für den Verzögerer (§2.2: nur diese Typen).
fn delay_value(v: ExprValue) -> ExprValue {
    match v {
        ExprValue::Int(_) => v,
        other => ExprValue::Int(other.as_int()),
    }
}

impl Form {
    /// Uhr des Zeittakts (ms seit dem Laden).
    pub fn clock_ms(&self) -> u64 {
        self.runtime.clock
    }

    /// Hat das Formular (oder ein eingebettetes) Elemente am Zeittakt (Timer, Verzögerer,
    /// Animator)?
    pub fn has_clock_work(&self) -> bool {
        self.providers
            .iter()
            .any(|p| matches!(p.state, ProviderState::Timer | ProviderState::Delayer))
            || self.nodes.iter().any(is_animator)
            || self.docked.iter().any(|d| d.form.has_clock_work())
    }

    /// Stellt die Uhr auf `now_ms` (ms seit dem Laden, nicht rückwärts) und führt aus, was bis
    /// dahin fällig ist: Timer-Aktionen, Meldungen der Verzögerer, Bildwechsel der Animatoren.
    /// Liefert, ob neu gezeichnet werden muss. Eingebettete Formulare laufen mit.
    pub fn advance_clock(&mut self, now_ms: u64) -> bool {
        let now = now_ms.max(self.runtime.clock);
        self.runtime.clock = now;
        let mut values_changed = false;
        values_changed |= self.run_timers(now);
        values_changed |= self.run_delays(now);
        if values_changed {
            self.relayout();
        }
        let mut redraw = values_changed;
        redraw |= self.update_animators();
        for k in 0..self.docked.len() {
            redraw |= self.docked[k].form.advance_clock(now_ms);
        }
        redraw
    }

    /// Nächster Zeitpunkt (ms seit dem Laden), an dem sich etwas ändern kann; `None` = nichts
    /// geplant.
    pub fn next_wakeup(&self) -> Option<u64> {
        let now = self.runtime.clock;
        let mut best: Option<u64> = None;
        let mut take = |t: u64| best = Some(best.map_or(t, |b| b.min(t)));
        for &t in self.runtime.timers.values() {
            take(t.max(now));
        }
        for (name, d) in &self.runtime.delays {
            if d.input != d.output {
                let iv = self
                    .providers
                    .get(name)
                    .and_then(|p| p.interval_ms)
                    .unwrap_or(DEFAULT_INTERVAL_MS);
                take((d.changed_at + iv).max(now));
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if !is_animator(n) || !n.visible {
                continue;
            }
            if let Some(iv) = self
                .animation_interval(i)
                .filter(|_| self.animator_running(i))
            {
                take((now / iv + 1) * iv);
            }
        }
        for d in &self.docked {
            if let Some(t) = d.form.next_wakeup() {
                take(t);
            }
        }
        best
    }

    // ------------------------------------------------------------------ Timer

    /// Nach `Enabled`/`Interval` aus einem Skript: ein laufender Timer zählt ab der aktuellen
    /// Uhrzeit neu (erster Aufruf ein Intervall später) [UNBESTÄTIGT].
    pub(super) fn restart_timer(&mut self, name: &str) {
        let Some(p) = self.providers.get(name) else {
            return;
        };
        if !matches!(p.state, ProviderState::Timer) {
            return;
        }
        let key = p.name.to_ascii_lowercase();
        let iv = p.interval_ms.unwrap_or(DEFAULT_INTERVAL_MS).max(1);
        if self.timer_running(p) {
            self.runtime.timers.insert(key, self.runtime.clock + iv);
        } else {
            self.runtime.timers.remove(&key);
        }
    }

    fn timer_running(&self, p: &SkinProvider) -> bool {
        if !p.enabled {
            return false;
        }
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        self.provider_output(p, "Data", &snapshot, 0)
            .is_some_and(|v| v.is_true())
    }

    /// Timer: alle `Interval` ms die an `Action` gebundene Aktion, solange er läuft; erster
    /// Aufruf ein Intervall nach dem Start [UNBESTÄTIGT].
    fn run_timers(&mut self, now: u64) -> bool {
        let timers: Vec<(String, String, bool, u64)> = self
            .providers
            .iter()
            .filter(|p| matches!(p.state, ProviderState::Timer))
            .map(|p| {
                (
                    p.name.to_ascii_lowercase(),
                    p.name.clone(),
                    self.timer_running(p),
                    p.interval_ms.unwrap_or(DEFAULT_INTERVAL_MS).max(1),
                )
            })
            .collect();
        // laufende Timer: fällig ab; abgeschaltete vergessen
        let mut active: Vec<(String, String, u64)> = Vec::new();
        for (key, name, running, iv) in timers {
            if running {
                self.runtime.timers.entry(key.clone()).or_insert(now + iv);
                active.push((key, name, iv));
            } else {
                self.runtime.timers.remove(&key);
            }
        }
        // Aufrufe in zeitlicher Reihenfolge über alle Timer (gleiche Zeit: Reihenfolge der
        // Provider); höchstens MAX_CATCH_UP je Timer, danach nicht nachholen
        let mut changed = false;
        let mut calls: HashMap<String, usize> = HashMap::new();
        loop {
            let next = active
                .iter()
                .filter_map(|(k, n, iv)| Some((*self.runtime.timers.get(k)?, k, n, *iv)))
                .filter(|(due, ..)| *due <= now)
                .min_by_key(|(due, ..)| *due)
                .map(|(due, k, n, iv)| (due, k.clone(), n.clone(), iv));
            let Some((due, key, name, iv)) = next else {
                break;
            };
            let c = calls.entry(key.clone()).or_insert(0);
            if *c >= MAX_CATCH_UP {
                self.runtime.timers.insert(key, now + iv);
                continue;
            }
            *c += 1;
            self.runtime.timers.insert(key.clone(), due + iv);
            changed |= self.fire_timer(&name);
            // der Aufruf kann Timer abgeschaltet haben
            let still = self
                .providers
                .get(&name)
                .is_some_and(|p| self.timer_running(p));
            if !still {
                self.runtime.timers.remove(&key);
            }
        }
        changed
    }

    /// Ein Aufruf eines Timers: die gebundene Aktion (`ScriptableEventHandler` mit `Sender` =
    /// Timer, Zähler: Schritt, sonst Aktion über die Aktions-Schnittstelle).
    fn fire_timer(&mut self, name: &str) -> bool {
        let Some(b) = self
            .providers
            .get(name)
            .and_then(|p| p.input("Action"))
            .cloned()
        else {
            return false;
        };
        let sender = Value::Obj(Obj::Host(HostRef {
            kind: HostKind::Provider,
            name: name.to_owned(),
        }));
        self.fire_bound_action(b.source.trim(), b.source_pin.trim(), sender)
    }

    /// Führt die über eine Verknüpfung `Source`/`SourcePin` gebundene Aktion aus. Liefert, ob
    /// sich Werte geändert haben können.
    pub(super) fn fire_bound_action(&mut self, source: &str, pin: &str, sender: Value) -> bool {
        if source.is_empty() {
            return false;
        }
        let class = self.providers.get(source).map(|p| p.class.clone());
        match class {
            Some(c) if c.eq_ignore_ascii_case("ScriptableEventHandler") => {
                match self.run_event_handler_nested(source, sender, Value::Nil, 0) {
                    Ok(changed) => changed,
                    Err(e) => {
                        self.report_runtime(format!("Timer → „{source}“: {e}"));
                        false
                    }
                }
            }
            Some(_) if self.providers.signal(source) => true,
            _ => {
                let name = if pin.is_empty() || pin.eq_ignore_ascii_case("Action") {
                    source.to_owned()
                } else {
                    format!("{source}.{pin}")
                };
                self.execute_action(&name);
                true
            }
        }
    }

    // ------------------------------------------------------------- Verzögerer

    /// Verzögerer: `Result` folgt `Value1` erst `Interval` ms nach dessen letzter Änderung.
    fn run_delays(&mut self, now: u64) -> bool {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        let inputs: Vec<(String, Option<ExprValue>, u64)> = self
            .providers
            .iter()
            .filter(|p| matches!(p.state, ProviderState::Delayer))
            .map(|p| {
                (
                    p.name.to_ascii_lowercase(),
                    self.provider_input(p, "Value1", &snapshot, 0)
                        .map(delay_value),
                    p.interval_ms.unwrap_or(DEFAULT_INTERVAL_MS),
                )
            })
            .collect();
        let mut changed = false;
        for (key, input, iv) in inputs {
            let Some(input) = input else {
                continue;
            };
            let d = self.runtime.delays.entry(key).or_insert_with(|| Delay {
                input: input.clone(),
                changed_at: now,
                output: input.clone(),
            });
            if d.input != input {
                d.input = input;
                d.changed_at = now;
            }
            if d.output != d.input && now >= d.changed_at + iv {
                d.output = d.input.clone();
                changed = true;
            }
        }
        changed
    }

    /// Gemeldeter Wert eines Verzögerers (`Result`), sobald der Zeittakt ihn kennt.
    pub(super) fn delayed_output(&self, p: &SkinProvider, pin: &str) -> Option<ExprValue> {
        if !matches!(p.state, ProviderState::Delayer) || !pin.eq_ignore_ascii_case("Result") {
            return None;
        }
        self.runtime
            .delays
            .get(&p.name.to_ascii_lowercase())
            .map(|d| d.output.clone())
    }

    // --------------------------------------------------------------- Animator

    fn animation_interval(&self, i: usize) -> Option<u64> {
        props::value(&self.nodes[i].properties, "AnimationInterval")
            .and_then(props::parse_int)
            .and_then(|v| u64::try_from(v).ok())
            .filter(|&v| v > 0)
    }

    /// Läuft der Animator (`Accessibility` ≠ 0, Vorgabe an)?
    fn animator_running(&self, i: usize) -> bool {
        let snapshot: Vec<bool> = self.nodes.iter().map(|n| n.visible).collect();
        self.nodes[i]
            .bindings
            .iter()
            .filter(|b| b.target_pin.eq_ignore_ascii_case("Accessibility"))
            .all(|b| {
                self.source_value(&b.source, &b.source_pin, &snapshot)
                    .map(|v| b.apply(v))
                    .is_none_or(|v| v.is_true())
            })
    }

    /// Bild eines Animators: ⌊Uhr / Intervall⌋ mod Bildzahl (gemeinsamer Takt ab dem Laden);
    /// ohne `AnimationInterval` oder angehalten Bild 0 [UNBESTÄTIGT: angehalten].
    /// `AnimationReserved` wird nicht ausgewertet (beobachtet ohne Wirkung).
    pub fn animator_frame(&self, i: usize) -> u32 {
        let frames = self
            .texture_of(i)
            .and_then(|t| self.image_named(&t.image))
            .map_or(1, |img| img.frame_count().max(1));
        match self.animation_interval(i) {
            Some(iv) if self.animator_running(i) => {
                ((self.runtime.clock / iv) % u64::from(frames)) as u32
            }
            _ => 0,
        }
    }

    /// Bilder der Animatoren neu bestimmen; `true` bei einem Wechsel.
    fn update_animators(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.nodes.len() {
            if !is_animator(&self.nodes[i]) {
                continue;
            }
            let f = self.animator_frame(i);
            if self.runtime.frames.insert(i, f).is_some_and(|old| old != f) {
                changed |= self.nodes[i].visible;
            }
        }
        if changed {
            // Bindungen an `AnimationFrameIndex`
            self.relayout();
        }
        changed
    }

    // --------------------------------------------------------------- OnResize

    /// `OnResize` für Elemente, deren Größe sich seit dem letzten Layout geändert hat (nicht
    /// beim ersten Layout [UNBESTÄTIGT]). Liefert, ob ein Skript lief.
    pub(super) fn fire_resize_events(&mut self) -> bool {
        if self.runtime.in_resize {
            return false;
        }
        let sizes: Vec<Option<(i32, i32)>> = self
            .nodes
            .iter()
            .map(|n| n.visible.then_some((n.rect.w, n.rect.h)))
            .collect();
        let old = std::mem::replace(&mut self.runtime.sizes, sizes.clone());
        if old.is_empty() {
            return false;
        }
        let names: Vec<String> = (0..self.nodes.len())
            .filter(|&k| {
                matches!((old.get(k).copied().flatten(), sizes[k]), (Some(a), Some(b)) if a != b)
            })
            .filter(|&k| props::value(&self.nodes[k].properties, "OnResize").is_some())
            .filter_map(|k| self.nodes[k].name.clone())
            .collect();
        if names.is_empty() {
            return false;
        }
        self.runtime.in_resize = true;
        let mut ran = false;
        for name in names {
            match self.run_element_event(&name, "Resize", Vec::new()) {
                Ok(r) => ran |= r,
                Err(e) => self.report_runtime(e),
            }
        }
        self.runtime.in_resize = false;
        ran
    }
}

fn is_animator(n: &super::Node) -> bool {
    n.kind == NodeKind::Control && n.class.eq_ignore_ascii_case("Animator")
}
