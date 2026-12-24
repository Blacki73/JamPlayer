#!/bin/bash
# Teststufen für `make ci`, `make test-gui`, `make test-desktop`, `make test-wayland` (F5b).
#
#   tools/ci-run.sh [--build] GRUPPE...
#
# Jede GRUPPE ist eine durch Leerzeichen getrennte Liste von Stufen; die Stufen einer Gruppe
# laufen gleichzeitig, die Gruppen nacheinander. Mit --build werden vorher alle Testprogramme
# der genannten Stufen mit genau denselben cargo-Aufrufen gebaut (`--no-run`), damit sich die
# gleichzeitigen Läufe nicht um die Sperre des Build-Verzeichnisses streiten (cargo hält sie nur
# beim Bauen, nicht beim Ausführen der Tests).
#
# Stufen: test, formats, fuzz (H1: Kurzlauf aller Fuzz-Ziele, fester Startwert), gui-player (in
# GUI_SHARDS Teilen, je eigener Bildschirm), gui-editor, desktop, wayland. Jede Stufe schreibt nach target/ci-logs/<stufe>.log; bei Fehlschlag wird
# das Protokoll der Stufe vollständig ausgegeben. Jede Stufe mit Bildschirm hat ihr eigenes
# Xvfb (`xvfb-run -a`), die Desktop-Stufe ihren eigenen Session-Bus; jede Stufe bekommt eigene
# XDG-Verzeichnisse (Einstellungen, Bibliothek, Zwischenspeicher), damit gleichzeitig laufende
# Programme sich nicht in die Quere kommen.
#
# Umgebung: CARGO (cargo), TEST_THREADS (Threads der Unit-Tests, Vorgabe nproc), GUI_SHARDS
# (Teile der jamplayer-Oberflächentests, Vorgabe 3), FUZZ_CI_SECS (Sekunden je Fuzz-Ziel im
# Kurzlauf, Vorgabe 1), FUZZ_CI_JOBS (gleichzeitige Ziele, Vorgabe 4).
set -u

CARGO=${CARGO:-cargo}
TEST_THREADS=${TEST_THREADS:-$(nproc 2> /dev/null || echo 4)}
GUI_SHARDS=${GUI_SHARDS:-3}
root=$(cd "$(dirname "$0")/.." && pwd)
logs="$root/target/ci-logs"
cd "$root" || exit 1
# Oberflächentexte der Tests auf Deutsch (V5)
export LANG=C.UTF-8 LC_ALL= LC_MESSAGES=
export RUST_TEST_THREADS="$TEST_THREADS"

have() { command -v "$1" > /dev/null 2>&1; }

# cargo-Aufrufe je Stufe (ohne die Argumente nach `--`); dieselben Aufrufe baut --build.
# Die Stufen mit Bildschirm wählen ihr Testprogramm mit `--workspace --test NAME`: mit `-p`
# wären die Abhängigkeiten anders vereinheitlicht, und cargo baute bei jedem Wechsel zwischen
# Unit-Tests und Oberflächentests jam-net, jamplayer und Teile von rustls neu (etwa 50 s je
# Lauf; das Programm `jamplayer` hat keinen Hash im Namen und wird überschrieben).
cargo_args() {
    case $1 in
        test) echo "test --workspace" ;;
        formats) echo "test -p jam-audio --test formats --test lossless --test lossy --test dsd_tracker_midi" \
            "|test -p jam-audio --no-default-features --test lossy" ;;
        fuzz) echo "build --workspace --bin jam-fuzz" ;;
        gui-*) echo "test --workspace --test gui" ;;
        desktop) echo "test --workspace --test desktop" ;;
        wayland) echo "test --workspace --test wayland" ;;
    esac
}

# Namen der (ignorierten) Tests in tests/gui.rs des Pakets unter $1 (apps/…): das gebaute
# Testprogramm aus den cargo-Meldungen, dann dessen Liste. `--workspace --test gui` startet
# beide gui-Programme; mit `--exact` und den Namen des einen läuft im anderen nichts.
gui_names() {
    local exe
    exe=$($CARGO test --workspace --test gui --no-run --message-format=json 2> /dev/null |
        grep "\"src_path\":\"[^\"]*/$1/tests/gui.rs\"" |
        sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | head -n 1)
    [ -n "$exe" ] || return 1
    "$exe" --ignored --list 2> /dev/null | sed -n 's/: test$//p'
}

# Stufe ausführen (Ausgabe geht ins Protokoll)
run_stage() {
    local stage=$1 n=$2
    local xvfb=(xvfb-run -a -n $((90 + 10 * n)))
    local names=() t i k
    case $stage in
        test)
            $CARGO test --workspace
            ;;
        fuzz)
            # H1: alle Fuzz-Ziele kurz mit festem Startwert (Funde → Exit-Code 1, Eingaben
            # unter target/ci-logs/fuzz/findings/)
            rm -rf "$logs/fuzz"
            target/debug/jam-fuzz all --secs "${FUZZ_CI_SECS:-1}" --seed 1 \
                --jobs "${FUZZ_CI_JOBS:-4}" --out "$logs/fuzz"
            ;;
        formats)
            # Formattests mit selbst erzeugten Dateien, zusätzlich ohne Opus
            $CARGO test -p jam-audio --test formats --test lossless --test lossy \
                --test dsd_tracker_midi -- --ignored &&
                $CARGO test -p jam-audio --no-default-features --test lossy -- --ignored opus
            ;;
        gui-player*)
            if ! have xvfb-run; then
                echo "$stage: xvfb-run nicht gefunden – übersprungen (Paket xvfb, siehe Containerfile)"
                return 0
            fi
            # Teil k von GUI_SHARDS: jeder GUI_SHARDS-te Test der Liste (ohne Nummer: alle)
            k=${stage#gui-player}
            k=${k#-}
            local shards=$GUI_SHARDS
            if [ -z "$k" ]; then
                k=1
                shards=1
            fi
            i=0
            while read -r t; do
                if [ $((i % shards)) -eq $((k - 1)) ]; then
                    names+=("$t")
                fi
                i=$((i + 1))
            done < <(gui_names apps/jamplayer)
            if [ ${#names[@]} -eq 0 ]; then
                echo "$stage: keine Tests gefunden"
                return 1
            fi
            "${xvfb[@]}" -s "-screen 0 640x480x24" \
                $CARGO test --workspace --test gui -- --ignored --nocapture --test-threads=1 \
                --exact "${names[@]}"
            ;;
        gui-editor)
            if ! have xvfb-run; then
                echo "$stage: xvfb-run nicht gefunden – übersprungen (Paket xvfb, siehe Containerfile)"
                return 0
            fi
            mapfile -t names < <(gui_names apps/jam-skin-editor)
            if [ ${#names[@]} -eq 0 ]; then
                echo "$stage: keine Tests gefunden"
                return 1
            fi
            "${xvfb[@]}" -s "-screen 0 1280x1024x24" \
                $CARGO test --workspace --test gui -- --ignored --nocapture --test-threads=1 \
                --exact "${names[@]}"
            ;;
        desktop)
            if ! have xvfb-run || ! have dbus-run-session || ! have playerctl; then
                echo "desktop: xvfb-run, dbus-run-session oder playerctl fehlt – übersprungen"
                return 0
            fi
            "${xvfb[@]}" -s "-screen 0 640x480x24" dbus-run-session -- \
                $CARGO test --workspace --test desktop -- --ignored --nocapture --test-threads=1
            ;;
        wayland)
            CARGO="$CARGO" tools/wayland-test.sh
            ;;
        *)
            echo "unbekannte Stufe: $stage"
            return 2
            ;;
    esac
}

# Stufennamen auflösen: gui-player → gui-player-1 … gui-player-N
expand() {
    local s
    for s in "$@"; do
        if [ "$s" = gui-player ] && [ "$GUI_SHARDS" -gt 1 ]; then
            local k
            for k in $(seq 1 "$GUI_SHARDS"); do
                echo "gui-player-$k"
            done
        else
            echo "$s"
        fi
    done
}

now_ms() { echo $(($(date +%s%N) / 1000000)); }
secs() { printf '%d.%d' $(($1 / 1000)) $((($1 % 1000) / 100)); }

build=""
if [ "${1:-}" = --build ]; then
    build=1
    shift
fi
mkdir -p "$logs"
summary="$logs/summary.txt"
: > "$summary"
start=$(now_ms)
failed=0

if [ -n "$build" ]; then
    t0=$(now_ms)
    seen="|"
    : > "$logs/build.log"
    for stage in $(expand "$@"); do
        IFS='|' read -r -a calls <<< "$(cargo_args "$stage")"
        for c in "${calls[@]}"; do
            case $seen in *"|$c|"*) continue ;; esac
            seen="$seen$c|"
            # `cargo build` (fuzz) kennt kein --no-run
            norun=--no-run
            case $c in build*) norun= ;; esac
            # shellcheck disable=SC2086 # Argumente bewusst getrennt
            echo "== $CARGO $c $norun" >> "$logs/build.log"
            if ! $CARGO $c $norun >> "$logs/build.log" 2>&1; then
                echo "ci: Bauen fehlgeschlagen ($CARGO $c $norun):"
                cat "$logs/build.log"
                exit 1
            fi
        done
    done
    line=$(printf '%-14s %7s s  ok' build "$(secs $(($(now_ms) - t0)))")
    echo "ci: $line"
    echo "$line" >> "$summary"
fi

n=0
for group in "$@"; do
    pids=()
    names=()
    begin=()
    for stage in $(expand $group); do
        n=$((n + 1))
        home="$logs/$stage.home"
        rm -rf "$home"
        mkdir -p "$home/config" "$home/data" "$home/cache"
        (
            export XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" \
                XDG_CACHE_HOME="$home/cache"
            run_stage "$stage" "$n"
        ) > "$logs/$stage.log" 2>&1 &
        pids+=($!)
        names+=("$stage")
        begin+=("$(now_ms)")
        # versetzt starten (Bildschirmnummern, Programmstarts)
        sleep 0.3
    done
    echo "ci: gleichzeitig: ${names[*]}"
    # in Reihenfolge des Endes melden
    left=${#pids[@]}
    done_=()
    while [ "$left" -gt 0 ]; do
        for i in "${!pids[@]}"; do
            [ -n "${done_[$i]:-}" ] && continue
            if ! kill -0 "${pids[$i]}" 2> /dev/null; then
                wait "${pids[$i]}"
                rc=$?
                done_[$i]=1
                left=$((left - 1))
                d=$(secs $(($(now_ms) - ${begin[$i]})))
                if [ "$rc" -eq 0 ]; then
                    line=$(printf '%-14s %7s s  ok' "${names[$i]}" "$d")
                    echo "ci: $line"
                else
                    line=$(printf '%-14s %7s s  FEHLER (rc=%d)' "${names[$i]}" "$d" "$rc")
                    echo "ci: $line – Protokoll target/ci-logs/${names[$i]}.log:"
                    echo "----- ${names[$i]} -----"
                    cat "$logs/${names[$i]}.log"
                    echo "----- Ende ${names[$i]} -----"
                    failed=1
                fi
                echo "$line" >> "$summary"
            fi
        done
        sleep 0.5
    done
    [ "$failed" -eq 0 ] || break
done

line=$(printf '%-14s %7s s' gesamt "$(secs $(($(now_ms) - start)))")
echo "ci: $line"
echo "$line" >> "$summary"
if [ "$failed" -ne 0 ]; then
    echo "ci: fehlgeschlagen (Übersicht target/ci-logs/summary.txt)"
    exit 1
fi
