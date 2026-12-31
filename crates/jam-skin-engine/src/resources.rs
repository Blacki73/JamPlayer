//! Ressourcen-Verzeichnis: Farben, Schriften und Texturen nach ID
//! (`docs/spec/skin-resources.md` v0.1).
//!
//! Das Verzeichnis hält die Einträge unaufgelöst. Verweise werden erst bei der Abfrage
//! aufgelöst (§7), damit spätere Änderungen zur Laufzeit (Skripte: `SetupResource`) sofort bei
//! allen Elementen wirken, die den Eintrag benutzen.

use std::collections::HashMap;

use jam_skin_format::xml::Element;

use crate::props;

/// Art eines Verzeichniseintrags (§1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResourceClass {
    /// `TACLResourceColor`
    Color,
    /// `TASEFont`, `TACLResourceFont`
    Font,
    /// `TASETexture`, `TACLResourceTexture`
    Texture,
    /// andere Klasse
    Other,
}

impl ResourceClass {
    /// Klasse zu `ResourceClassName` (ohne Beachtung der Groß-/Kleinschreibung).
    pub fn from_name(name: &str) -> Self {
        let n = name.trim();
        let eq = |t: &str| n.eq_ignore_ascii_case(t);
        if eq("TACLResourceColor") {
            ResourceClass::Color
        } else if eq("TASEFont") || eq("TACLResourceFont") {
            ResourceClass::Font
        } else if eq("TASETexture") || eq("TACLResourceTexture") {
            ResourceClass::Texture
        } else {
            ResourceClass::Other
        }
    }
}

/// Ein Eintrag des Verzeichnisses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceEntry {
    /// `ID` (Groß-/Kleinschreibung zählt beim Nachschlagen).
    pub id: String,
    /// `ResourceClassName`
    pub class_name: String,
    /// Das Element `property name="Resource"` mit Attributen und Unterwerten.
    pub resource: Element,
}

impl ResourceEntry {
    /// Klasse des Eintrags.
    pub fn class(&self) -> ResourceClass {
        ResourceClass::from_name(&self.class_name)
    }
}

/// Ressourcen-Verzeichnis eines Skins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resources {
    entries: HashMap<String, ResourceEntry>,
    order: Vec<String>,
    generation: u64,
    update_depth: u32,
}

impl Resources {
    /// Leeres Verzeichnis.
    pub fn new() -> Self {
        Self::default()
    }

    /// Liest `skin/properties/resources` aus dem Schema (§1). Warnungen werden angehängt.
    pub fn from_schema(schema: &Element, warnings: &mut Vec<String>) -> Self {
        let mut r = Resources::new();
        let groups = schema
            .children_named("properties")
            .flat_map(|p| p.children.iter())
            .filter(|g| g.name.eq_ignore_ascii_case("resources"));
        for group in groups {
            for item in group.children_named("item") {
                let list: Vec<&Element> = item
                    .children_named("property")
                    .chain(
                        item.children_named("properties")
                            .flat_map(|p| p.children_named("property")),
                    )
                    .collect();
                let find = |n: &str| {
                    list.iter().copied().find(|p| {
                        p.get_attr("name")
                            .is_some_and(|x| x.eq_ignore_ascii_case(n))
                    })
                };
                let Some(id) = find("ID").and_then(|p| p.get_attr("value")) else {
                    warnings.push("Ressourcen-Eintrag ohne ID ignoriert".into());
                    continue;
                };
                let class_name = find("ResourceClassName")
                    .and_then(|p| p.get_attr("value"))
                    .unwrap_or_default()
                    .to_owned();
                let resource = find("Resource")
                    .cloned()
                    .unwrap_or_else(|| Element::new("property").attr("name", "Resource"));
                if r.entries.contains_key(id) {
                    warnings.push(format!("Ressource „{id}“ doppelt, erster Eintrag gilt"));
                    continue;
                }
                r.insert(ResourceEntry {
                    id: id.to_owned(),
                    class_name,
                    resource,
                });
            }
        }
        warnings.extend(r.check());
        r.generation = 0;
        r
    }

    fn insert(&mut self, entry: ResourceEntry) {
        if !self.entries.contains_key(&entry.id) {
            self.order.push(entry.id.clone());
        }
        self.entries.insert(entry.id.clone(), entry);
    }

    /// Prüft die Einträge und liefert Warnungen (z. B. negativer `Value`, §3.2).
    pub fn check(&self) -> Vec<String> {
        let mut w = Vec::new();
        for id in &self.order {
            let e = &self.entries[id];
            if e.class() == ResourceClass::Color {
                if let Some(v) = sub_value(&e.resource, "Value") {
                    if v.trim().starts_with('-') {
                        w.push(format!(
                            "Farbe „{id}“: negativer Value {v}, modulo 2³² verwendet"
                        ));
                    }
                }
            }
        }
        w
    }

    /// Eintrag nach ID (Groß-/Kleinschreibung zählt, §1).
    pub fn get(&self, id: &str) -> Option<&ResourceEntry> {
        self.entries.get(id)
    }

    /// Alle IDs in Lesereihenfolge.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.order.iter().map(String::as_str)
    }

    /// Anzahl der Einträge.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Ist das Verzeichnis leer?
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// Zähler, der bei jeder abgeschlossenen Änderung steigt (§7: Elemente neu zeichnen).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Fügt einen Eintrag ein oder ersetzt ihn (Skript: `SetupResource`).
    pub fn set(&mut self, entry: ResourceEntry) {
        self.insert(entry);
        self.changed();
    }

    /// Entfernt einen Eintrag.
    pub fn remove(&mut self, id: &str) -> Option<ResourceEntry> {
        let e = self.entries.remove(id)?;
        self.order.retain(|x| x != id);
        self.changed();
        Some(e)
    }

    /// Beginnt eine Folge von Änderungen (`BeginUpdateResources`).
    pub fn begin_update(&mut self) {
        self.update_depth += 1;
    }

    /// Schließt eine Folge von Änderungen ab (`EndUpdateResources`).
    pub fn end_update(&mut self) {
        self.update_depth = self.update_depth.saturating_sub(1);
        self.changed();
    }

    fn changed(&mut self) {
        if self.update_depth == 0 {
            self.generation += 1;
        }
    }

    fn entry_of(&self, id: &str, class: ResourceClass) -> Option<&ResourceEntry> {
        self.get(id).filter(|e| e.class() == class)
    }

    // ------------------------------------------------------------------ Farben (§3)

    /// Farbe eines Verzeichniseintrags (ARGB), mit Vererbung und Deckkraft (§3.3).
    pub fn color(&self, id: &str) -> Option<u32> {
        self.color_chain(id, &mut Vec::new())
    }

    fn color_chain(&self, id: &str, chain: &mut Vec<String>) -> Option<u32> {
        let e = self.entry_of(id, ResourceClass::Color)?;
        chain.push(id.to_owned());
        let own = ColorRef::parse_resource(&e.resource);
        let out = self.resolve_with(&own, chain);
        chain.pop();
        out
    }

    fn resolve_with(&self, c: &ColorRef, chain: &mut Vec<String>) -> Option<u32> {
        // Verweis vor eigenem Wert; Verweise in die eigene Kette werden ignoriert (§2)
        let from_id =
            c.id.as_deref()
                .filter(|id| !chain.iter().any(|x| x == id))
                .and_then(|id| self.color_chain(id, chain));
        let base = from_id.or(c.value)?;
        Some(apply_opacity(base, c.opacity))
    }

    /// Löst eine Elementfarbe auf (§3.3). `None` = nicht gesetzt bzw. nicht auflösbar.
    pub fn resolve_color(&self, c: &ColorRef) -> Option<u32> {
        self.resolve_with(c, &mut Vec::new())
    }

    // ------------------------------------------------------------------ Texturen (§4)

    /// Löst eine Bildeigenschaft auf (§4.1): Bildname plus zusammengeführte Zusatzattribute.
    pub fn resolve_texture(&self, t: &TextureRef) -> Option<ResolvedTexture> {
        let mut attrs = t.attrs.clone();
        let mut chain = Vec::new();
        let image = self.texture_with(t, &mut attrs, &mut chain)?;
        Some(ResolvedTexture { image, attrs })
    }

    /// N13 (Diagnose, `jam-theme res`): IDs der Texturen-Einträge, die [`Resources::
    /// resolve_texture`] für `t` der Reihe nach besucht (nächste zuerst).
    pub fn texture_chain(&self, t: &TextureRef) -> Vec<String> {
        let mut chain = Vec::new();
        let _ = self.texture_with(t, &mut Vec::new(), &mut chain);
        chain
    }

    fn texture_with(
        &self,
        t: &TextureRef,
        attrs: &mut Vec<(String, String)>,
        chain: &mut Vec<String>,
    ) -> Option<String> {
        if let Some(link) = t.link.as_deref() {
            if !chain.iter().any(|x| x == link) {
                if let Some(e) = self.entry_of(link, ResourceClass::Texture) {
                    chain.push(link.to_owned());
                    let inner = TextureRef::parse(&e.resource);
                    // nähere Stufe überschreibt (§4.1 [UNBESTÄTIGT])
                    merge_attrs(attrs, &inner.attrs);
                    if let Some(img) = self.texture_with(&inner, attrs, chain) {
                        return Some(img);
                    }
                }
            }
        }
        t.value.clone()
    }

    // ------------------------------------------------------------------ Schriften (§5)

    /// Löst eine Schriftangabe am Element auf (`property name="Font"`, §5).
    ///
    /// Zeigt der Verweis (`ID`, auch `link`) des Elements auf einen Eintrag der Klasse
    /// `TACLResourceFont`, wird er samt Kette ignoriert; es gelten nur die eigenen Unterwerte
    /// (§5 v0.2; v0.3: nur außerhalb der Listen, siehe [`Resources::resolve_list_font`]).
    /// Ketten zwischen Einträgen bleiben unberührt.
    pub fn resolve_font(&self, font: &Element) -> FontSpec {
        self.resolve_font_with(font, false)
    }

    /// Schriftangabe einer Liste (`Playlist`, `MLTable`, `MLGroupingTree`, Menü): Verweise auf
    /// `TACLResourceFont` wirken normal (§5 v0.3).
    pub fn resolve_list_font(&self, font: &Element) -> FontSpec {
        self.resolve_font_with(font, true)
    }

    fn resolve_font_with(&self, font: &Element, list: bool) -> FontSpec {
        if list {
            return self.font_stage(font, &mut Vec::new());
        }
        let target = sub_value(font, "ID")
            .or_else(|| font.get_attr("link"))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|id| self.entry_of(id, ResourceClass::Font));
        if target.is_some_and(|e| e.class_name.trim().eq_ignore_ascii_case("TACLResourceFont")) {
            return FontSpec::parse_stage(font, self).over(FontSpec::default());
        }
        self.font_stage(font, &mut Vec::new())
    }

    /// Schrift eines Verzeichniseintrags.
    pub fn font(&self, id: &str) -> Option<FontSpec> {
        let e = self.entry_of(id, ResourceClass::Font)?;
        let mut chain = vec![id.to_owned()];
        Some(self.font_stage(&e.resource, &mut chain))
    }

    fn font_stage(&self, el: &Element, chain: &mut Vec<String>) -> FontSpec {
        let base_id = sub_value(el, "ID")
            .or_else(|| el.get_attr("link"))
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let base = match base_id {
            Some(id) if !chain.iter().any(|x| x == id) => {
                match self.entry_of(id, ResourceClass::Font) {
                    Some(e) => {
                        chain.push(id.to_owned());
                        let f = self.font_stage(&e.resource, chain);
                        chain.pop();
                        f
                    }
                    None => FontSpec::default(),
                }
            }
            _ => FontSpec::default(),
        };
        let own = FontSpec::parse_stage(el, self);
        own.over(base)
    }
}

/// Deckkraft anwenden: `A' = round(A · Opacity / 255)`, RGB bleibt (§3.3).
pub fn apply_opacity(argb: u32, opacity: Option<u8>) -> u32 {
    match opacity {
        None => argb,
        Some(o) => {
            let a = argb >> 24;
            let na = (a * u32::from(o) + 127) / 255;
            (na << 24) | (argb & 0x00FF_FFFF)
        }
    }
}

/// Unterwert `name` (`property name=… value=…`) eines Elements.
fn sub<'a>(el: &'a Element, name: &str) -> Option<&'a Element> {
    el.children_named("property").find(|c| {
        c.get_attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

fn sub_value<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    sub(el, name)?.get_attr("value")
}

/// Unterwert `Value` bzw. Verzeichnisfarbe: vorzeichenlos 32 Bit; negative Werte modulo 2³²
/// (§3.2, Warnung über [`Resources::check`] bzw. beim Laden des Elements).
fn parse_unsigned_color(s: &str) -> Option<u32> {
    let v: i64 = s.trim().parse().ok()?;
    (-(1i64 << 31)..(1i64 << 32))
        .contains(&v)
        .then_some(v as u32)
}

/// Ergebnis beim Lesen einer Elementfarbe im Attribut (§3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrColor {
    /// gültig
    Valid(u32),
    /// Wert ≥ 2³¹: nicht gesetzt (Warnung)
    TooLarge,
    /// keine Zahl im 32-Bit-Bereich
    Invalid,
}

/// Elementfarbe im Attribut `value`: vorzeichenbehaftet 32 Bit (§3.2).
pub fn parse_attr_color(s: &str) -> AttrColor {
    match s.trim().parse::<i64>() {
        Ok(v) if (-(1i64 << 31)..(1i64 << 31)).contains(&v) => AttrColor::Valid(v as u32),
        Ok(v) if ((1i64 << 31)..(1i64 << 32)).contains(&v) => AttrColor::TooLarge,
        _ => AttrColor::Invalid,
    }
}

/// Farbangabe am Element oder im Verzeichnis, unaufgelöst (§3.1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ColorRef {
    /// eigener Wert (ARGB)
    pub value: Option<u32>,
    /// Verweis ins Verzeichnis
    pub id: Option<String>,
    /// `Opacity` 0–255
    pub opacity: Option<u8>,
}

impl ColorRef {
    /// Liest eine Elementfarbe (`property name="Color"`) in allen drei Formen. Gibt `None`
    /// zurück, wenn nichts gesetzt ist; Warnungen werden angehängt.
    pub fn parse_property(p: &Element, warnings: &mut Vec<String>) -> Option<ColorRef> {
        let mut c = ColorRef::default();
        if let Some(v) = p.get_attr("value") {
            match parse_attr_color(v) {
                AttrColor::Valid(x) => c.value = Some(x),
                AttrColor::TooLarge => warnings.push(format!(
                    "Farbe {v} im Attribut ≥ 2³¹: nicht gesetzt (vorzeichenbehaftet erwartet)"
                )),
                AttrColor::Invalid => warnings.push(format!("Farbe „{v}“ ungültig")),
            }
        }
        let inner = ColorRef::parse_resource(p);
        if let Some(v) = sub_value(p, "Value") {
            if v.trim().starts_with('-') {
                warnings.push(format!("Farbe: negativer Value {v}, modulo 2³² verwendet"));
            }
        }
        c.value = inner.value.or(c.value);
        c.id = inner.id;
        c.opacity = inner.opacity;
        (c.value.is_some() || c.id.is_some()).then_some(c)
    }

    /// Liest die Unterwerte `Value`, `ID`, `Opacity` (Verzeichniseintrag oder Elementfarbe).
    pub fn parse_resource(el: &Element) -> ColorRef {
        ColorRef {
            value: sub_value(el, "Value").and_then(parse_unsigned_color),
            id: sub_value(el, "ID")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            opacity: sub_value(el, "Opacity")
                .and_then(props::parse_int)
                .map(|o| o.clamp(0, 255) as u8),
        }
    }
}

/// Bildeigenschaft am Element oder Texturen-Eintrag, unaufgelöst (§4.1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextureRef {
    /// `value`: Name der Bildressource
    pub value: Option<String>,
    /// `link`: ID eines Texturen-Eintrags
    pub link: Option<String>,
    /// Zusatzattribute (`ColorMode`, `ColorID`, `MaskFrame` …)
    pub attrs: Vec<(String, String)>,
}

impl TextureRef {
    /// Liest `value`, `link` und die Zusatzattribute eines Elements.
    pub fn parse(el: &Element) -> TextureRef {
        let nonempty = |s: &str| {
            let s = s.trim();
            (!s.is_empty()).then(|| s.to_owned())
        };
        TextureRef {
            value: el.get_attr("value").and_then(nonempty),
            link: el.get_attr("link").and_then(nonempty),
            attrs: el
                .attributes
                .iter()
                .filter(|(k, _)| !matches!(k.as_str(), "name" | "value" | "link"))
                .cloned()
                .collect(),
        }
    }

    /// Ist etwas gesetzt?
    pub fn is_set(&self) -> bool {
        self.value.is_some() || self.link.is_some()
    }
}

fn merge_attrs(into: &mut Vec<(String, String)>, from: &[(String, String)]) {
    for (k, v) in from {
        if !into.iter().any(|(x, _)| x.eq_ignore_ascii_case(k)) {
            into.push((k.clone(), v.clone()));
        }
    }
}

/// Aufgelöste Textur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTexture {
    /// Name der Bildressource.
    pub image: String,
    /// Zusatzattribute; nähere Stufe vor fernerer.
    pub attrs: Vec<(String, String)>,
}

impl ResolvedTexture {
    /// Zusatzattribut (ohne Beachtung der Groß-/Kleinschreibung).
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// `ColorMode` (Vorgabe 0, §4.3).
    pub fn color_mode(&self) -> i32 {
        self.attr("ColorMode")
            .and_then(props::parse_int)
            .unwrap_or(0)
    }

    /// `ColorID`
    pub fn color_id(&self) -> Option<&str> {
        self.attr("ColorID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

/// Schriftstil (`Style`, Komma-Liste).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct FontStyle {
    /// `fsBold`
    pub bold: bool,
    /// `fsItalic`
    pub italic: bool,
    /// `fsUnderline`
    pub underline: bool,
    /// `fsStrikeout`
    pub strikeout: bool,
}

impl FontStyle {
    /// Liest eine Komma-Liste; leer = kein Stil. Unbekannte Werte werden ignoriert.
    pub fn parse(s: &str) -> FontStyle {
        let mut st = FontStyle::default();
        for t in s.split(',').map(str::trim) {
            let eq = |x: &str| t.eq_ignore_ascii_case(x);
            if eq("fsBold") {
                st.bold = true;
            } else if eq("fsItalic") {
                st.italic = true;
            } else if eq("fsUnderline") {
                st.underline = true;
            } else if eq("fsStrikeout") {
                st.strikeout = true;
            }
        }
        st
    }
}

/// Schatten einer Schrift (`TASEFont`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShadowSpec {
    /// `Blur`
    pub blur: Option<i32>,
    /// `Color` (ARGB)
    pub color: Option<u32>,
    /// `Direction` (`mzClient`, `mzTop`, `mzBottom` …)
    pub direction: Option<String>,
    /// `Size`
    pub size: Option<i32>,
    /// Feste Verschiebung je `Size` (dx, dy) statt `Direction`: Attribut `ShadowColor`
    /// (`skin-text.md` §2.1 v0.4, rechts unten).
    pub offset: Option<(i32, i32)>,
}

/// Aufgelöste Schriftangabe (§5). Nicht gesetzte Werte sind `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontSpec {
    /// `Name`
    pub name: Option<String>,
    /// `Height` (roh; negative Werte möglich)
    pub height: Option<i32>,
    /// Farbe (ARGB) aus `ColorID` bzw. `Color`
    pub color: Option<u32>,
    /// `Style`
    pub style: Option<FontStyle>,
    /// `Quality` (z. B. `fqAntialiased`)
    pub quality: Option<String>,
    /// `AllowColoration`
    pub allow_coloration: Option<bool>,
    /// `Shadow`
    pub shadow: ShadowSpec,
}

/// Windows-Farbe (`skin-text.md` §2.1): 0x00BBGGRR → deckendes ARGB; höchstes Byte 0xFF
/// (negativ) = Systemfarbe, Index im untersten Byte; alle Systemfarben ergeben Schwarz
/// (Index 8 beobachtet, übrige [UNBESTÄTIGT]).
pub fn windows_color(s: &str) -> Option<u32> {
    let v: i64 = s.trim().parse().ok()?;
    if !(-(1i64 << 31)..(1i64 << 32)).contains(&v) {
        return None;
    }
    let u = v as u32;
    if u >> 24 == 0xFF {
        return Some(0xFF00_0000);
    }
    let (r, g, b) = (u & 0xFF, (u >> 8) & 0xFF, (u >> 16) & 0xFF);
    Some(0xFF00_0000 | (r << 16) | (g << 8) | b)
}

/// Farbe in Schriften und Schatten: Wert modulo 2³², Attribut oder Unterwert `Value` (§3.2).
fn font_color(el: &Element, name: &str) -> Option<u32> {
    let p = sub(el, name)?;
    p.get_attr("value")
        .or_else(|| sub_value(p, "Value"))
        .and_then(parse_unsigned_color)
}

impl FontSpec {
    /// Kurzform `Name,Farbe,Höhe,Stil` (`skin-text.md` §2.1 v0.4): Farbe im Windows-Format
    /// 0x00BBGGRR (deckend; Systemfarben 0xFF0000nn → Schwarz), Stil als Bitmenge
    /// (1 kursiv, 2 fett, 4 unterstrichen, 8 durchgestrichen). `shadow_color` (Attribut
    /// `ShadowColor`, selbes Format): Schatten Size 1 nach rechts unten, Blur 0. Fehlende oder
    /// unlesbare Felder bleiben ungesetzt (§2), Felder nach dem vierten werden ignoriert.
    pub fn parse_short(value: &str, shadow_color: Option<&str>) -> FontSpec {
        let f: Vec<&str> = value.split(',').map(str::trim).collect();
        let field = |k: usize| f.get(k).copied().filter(|s| !s.is_empty());
        let style = field(3)
            .and_then(|s| s.parse::<i64>().ok())
            .map(|b| FontStyle {
                italic: b & 1 != 0,
                bold: b & 2 != 0,
                underline: b & 4 != 0,
                strikeout: b & 8 != 0,
            });
        let shadow = match shadow_color.and_then(windows_color) {
            Some(c) => ShadowSpec {
                blur: Some(0),
                color: Some(c),
                direction: None,
                size: Some(1),
                offset: Some((1, 1)),
            },
            None => ShadowSpec::default(),
        };
        FontSpec {
            name: field(0).map(str::to_owned),
            height: field(2).and_then(props::parse_int),
            color: field(1).and_then(windows_color),
            style,
            quality: None,
            allow_coloration: None,
            shadow,
        }
    }

    fn parse_stage(el: &Element, res: &Resources) -> FontSpec {
        // Kurzform `Name,Farbe,Höhe,Stil` als Wert ohne Unterwerte (`skin-text.md` §2.1). Ein
        // Wert ohne Komma (z. B. `Font.Main`) bleibt wie bisher ohne Wirkung (Rückfrage 62a)
        if el.children_named("property").next().is_none() {
            if let Some(v) = el.get_attr("value").filter(|v| v.contains(',')) {
                return FontSpec::parse_short(v, el.get_attr("ShadowColor"));
            }
        }
        let int = |e: &Element, n: &str| sub_value(e, n).and_then(props::parse_int);
        let text = |n: &str| sub_value(el, n).map(|s| s.trim().to_owned());
        // ColorID hat Vorrang vor Color derselben Stufe (§5 [UNBESTÄTIGT])
        let color = sub_value(el, "ColorID")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|id| res.color(id))
            .or_else(|| font_color(el, "Color"));
        let shadow = sub(el, "Shadow").map_or_else(ShadowSpec::default, |s| ShadowSpec {
            blur: int(s, "Blur"),
            color: font_color(s, "Color"),
            direction: sub_value(s, "Direction")
                .map(|d| d.trim().to_owned())
                .filter(|d| !d.is_empty()),
            size: int(s, "Size"),
            offset: None,
        });
        FontSpec {
            name: text("Name").filter(|s| !s.is_empty()),
            height: int(el, "Height"),
            color,
            style: sub_value(el, "Style").map(FontStyle::parse),
            quality: text("Quality").filter(|s| !s.is_empty()),
            allow_coloration: sub_value(el, "AllowColoration").and_then(props::parse_bool),
            shadow,
        }
    }

    /// Diese Stufe über `base` legen: gesetzte Werte überschreiben.
    fn over(self, base: FontSpec) -> FontSpec {
        FontSpec {
            name: self.name.or(base.name),
            height: self.height.or(base.height),
            color: self.color.or(base.color),
            style: self.style.or(base.style),
            quality: self.quality.or(base.quality),
            allow_coloration: self.allow_coloration.or(base.allow_coloration),
            shadow: ShadowSpec {
                blur: self.shadow.blur.or(base.shadow.blur),
                color: self.shadow.color.or(base.shadow.color),
                direction: self.shadow.direction.or(base.shadow.direction),
                size: self.shadow.size.or(base.shadow.size),
                offset: self.shadow.offset.or(base.shadow.offset),
            },
        }
    }
}
