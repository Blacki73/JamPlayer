# JamPlayer – zentraler Einstieg für Build und Tests (siehe BUILD.md)
SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO ?= cargo
CONTAINER ?= podman
IMAGE ?= jamplayer-build
# F5b: Threads der Unit-Tests = Zahl der Kerne (statt fest 4); Teile der jamplayer-
# Oberflächentests, die in `make ci` gleichzeitig auf je eigenem Xvfb laufen
TEST_THREADS ?= $(shell nproc 2> /dev/null || echo 4)
GUI_SHARDS ?= 3
export RUST_TEST_THREADS := $(TEST_THREADS)
CI_RUN = env CARGO="$(CARGO)" TEST_THREADS="$(TEST_THREADS)" GUI_SHARDS="$(GUI_SHARDS)" tools/ci-run.sh
# Oberflächentexte der Tests auf Deutsch (V5: die Sprache folgt sonst LANG; C gilt als Deutsch)
test test-gui test-desktop test-wayland test-skin-scripts smoke: export LANG := C.UTF-8
test test-gui test-desktop test-wayland test-skin-scripts smoke: export LC_ALL :=
test test-gui test-desktop test-wayland test-skin-scripts smoke: export LC_MESSAGES :=

# Pakete: target/dist enthält die gestrippten Release-Binaries
DIST_BINDIR := target/dist

.PHONY: audit msrv bench fuzz icons themes themes-gen dist-build deb appimage dist all build release test test-formats test-gui test-desktop test-skin-scripts smoke test-wayland check fmt fmt-check clippy lint run editor doc clean ci container-image container-ci

all: build

build:
	$(CARGO) build --workspace

release:
	$(CARGO) build --workspace --release

# Programmsymbol als PNG (hicolor 32–256, Fensterbild) aus dem SVG neu erzeugen (U1); die
# Dateien sind eingecheckt, der Test von jam-icons prüft, dass sie aktuell sind
icons:
	$(CARGO) run -q -p jam-icons -- packaging/common/icons

# J2: mitgelieferte Skins aus themes/<name>/ (Text-XML + SVG) als .jamps nach target/themes
# (theme-jamdark.md §1; nicht eingecheckt). Die Pakete liefern sie unter
# /usr/share/jamplayer/skins aus.
THEMES_OUT ?= target/themes
themes:
	$(CARGO) build -q -p jam-tools --bin jam-theme
	@set -e; for d in themes/*/; do target/debug/jam-theme build "$$d" $(THEMES_OUT); done

# Quellen der Themes neu erzeugen (themes/<name>/gen/*.py, GPL: bevorzugte Form zur Bearbeitung,
# theme-jamdark.md §1); danach `make themes`
themes-gen:
	@set -e; for d in themes/*/gen/; do for f in "$$d"*.py; do python3 "$$f"; done; done

# BUG-021: Befehle mit Xvfb, dbus-run-session oder weston laufen unter `jam-reap`, das die
# dabei verwaisten Prozesse erntet (im Container räumt PID 1 sonst nicht ab).
# F5b: jam-reap gebaut und direkt gestartet, nicht über `cargo run` – das gab den Befehlen
# darunter CARGO_PKG_NAME, CARGO_MANIFEST_DIR usw. von jam-reap mit, und cargo baute deshalb in
# jedem Lauf jam-net, jamplayer und Teile von rustls neu (etwa 35 s je `make ci`).
REAP = $(CARGO) build -q -p jam-reap && target/debug/jam-reap

test:
	$(CARGO) test --workspace

# Formattests mit selbst erzeugten Dateien (benötigt flac, oggenc, lame, wavpack, ttaenc, mac,
# mpcenc, ffmpeg, opusenc – siehe Containerfile); zusätzlich ohne Opus (Feature abgeschaltet)
test-formats:
	$(CARGO) test -p jam-audio --test formats --test lossless --test lossy \
	  --test dsd_tracker_midi -- --ignored
	$(CARGO) test -p jam-audio --no-default-features --test lossy -- --ignored opus

# Smoke-Test der Skin-Oberfläche unter Xvfb (Testversion T1; benötigt xvfb – siehe Containerfile),
# danach der Skin-Editor (Z1) auf einem größeren Bildschirm.
# Ohne xvfb-run wird er mit Hinweis übersprungen.
# F5b: über tools/ci-run.sh (Protokolle je Stufe in target/ci-logs/, bei Fehler ausgegeben)
test-gui:
	$(REAP) $(CI_RUN) --build "gui-player gui-editor"

# Desktop-Einbindung (U1): MPRIS per playerctl, eine Instanz, Fensterbild – mit privatem
# Session-Bus (dbus-run-session) unter Xvfb; ohne die Werkzeuge übersprungen (siehe Containerfile).
test-desktop:
	$(REAP) $(CI_RUN) desktop

# Start unter Wayland ohne Bildschirm (weston headless, BUG-010); ohne weston übersprungen.
test-wayland:
	$(REAP) env CARGO="$(CARGO)" tools/wayland-test.sh

# T7: Smoke-Test der Testversion unter Xvfb (eigener Testskin, erzeugte WAVs, Klicks per XTEST;
# Exit-Code, Skriptfehler, Sitzung). Optional SMOKE_SKINS wie bei test-skin-scripts.
smoke:
	$(REAP) env CARGO="$(CARGO)" SMOKE_SKINS="$(SMOKE_SKINS)" tools/smoke-test.sh

# T6: Skripte im Betrieb unter Xvfb ohne Laufzeitfehler (nur lokal, nicht in ci). Fremde
# Skins liegen nicht im Repo; Pfade durch `:` getrennt, ohne SMOKE_SKINS der eigene Testskin:
#   make test-skin-scripts SMOKE_SKINS=/pfad/a.acs5:/pfad/b.acs4
SMOKE_SKINS ?=
test-skin-scripts:
	@if command -v xvfb-run > /dev/null 2>&1; then \
	  $(REAP) env JAM_SMOKE_SKINS="$(SMOKE_SKINS)" xvfb-run -a -s "-screen 0 1280x1024x24" \
	    $(CARGO) test -p jamplayer --test gui -- --ignored --nocapture --test-threads=1 \
	    skins_run_scripts_without_errors; \
	else \
	  echo "test-skin-scripts: xvfb-run nicht gefunden – übersprungen"; \
	fi

check:
	$(CARGO) check --workspace --all-targets

fmt:
	$(CARGO) fmt --all

fmt-check:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings
	$(CARGO) clippy -p jam-audio --no-default-features --all-targets -- -D warnings

lint: fmt-check clippy

run:
	$(CARGO) run -p jamplayer

editor:
	$(CARGO) run -p jam-skin-editor

doc:
	$(CARGO) doc --workspace --no-deps

# F5b: nach fmt-check und clippy einmal alle Testprogramme bauen, dann Unit- und Formattests
# gleichzeitig, danach die Stufen mit Bildschirm (jamplayer-Oberfläche in GUI_SHARDS Teilen,
# Skin-Editor, Wayland, Desktop) gleichzeitig, jede mit eigenem Xvfb bzw. weston und Session-Bus.
# Zeiten je Stufe in target/ci-logs/summary.txt.
ci: fmt-check clippy
	$(REAP) $(CI_RUN) --build "test formats fuzz" "gui-player gui-editor wayland desktop"

# H1: Fuzzing mit der eigenen Harness (crates/jam-fuzz, stable, Rückfrage 436). Jedes Ziel
# läuft FUZZ_SECS Sekunden in einem eigenen Prozess (Überwachung auf Panik, Hänger, Speicher);
# Funde mit Eingabe unter target/fuzz/findings/, Übersicht target/fuzz/summary.txt.
# Beispiele: make fuzz FUZZ_SECS=600 · make fuzz FUZZ_TARGETS="playlist net-hls" FUZZ_SEED=7
# Erneut ausführen: target/debug/jam-fuzz run ZIEL target/fuzz/findings/<fund>.case
FUZZ_SECS ?= 60
FUZZ_SEED ?= 1
FUZZ_TARGETS ?= all
FUZZ_JOBS ?= $(TEST_THREADS)
fuzz:
	$(CARGO) build -q --workspace --bin jam-fuzz
	target/debug/jam-fuzz $(FUZZ_TARGETS) --secs $(FUZZ_SECS) --seed $(FUZZ_SEED) \
	  --jobs $(FUZZ_JOBS) --out target/fuzz

# H6: Sicherheitsmeldungen. Holt die RustSec-Datenbank als Archiv nach AUDIT_DIR (nicht ins
# Repo) und gleicht Cargo.lock mit tools/audit.py ab (Funde: Exit-Code 1; „unmaintained“ nur als
# Hinweis). Braucht Netz, deshalb nicht in ci.
AUDIT_DIR ?= $(HOME)/.cache/jamplayer-audit
AUDIT_URL ?= https://github.com/rustsec/advisory-db/archive/refs/heads/main.tar.gz
audit:
	python3 tools/audit.py --selftest
	mkdir -p "$(AUDIT_DIR)"
	curl -fsSL -o "$(AUDIT_DIR)/advisory-db.tar.gz" "$(AUDIT_URL)"
	rm -rf "$(AUDIT_DIR)/db" && mkdir -p "$(AUDIT_DIR)/db"
	tar -xzf "$(AUDIT_DIR)/advisory-db.tar.gz" -C "$(AUDIT_DIR)/db"
	python3 tools/audit.py --db "$$(ls -d "$(AUDIT_DIR)"/db/*/ | head -n1)" Cargo.lock

# H6: Bau mit der kleinsten unterstützten Rust-Version (MSRV = `rust-version` im Workspace,
# vorgegeben von den oxideav-Crates). Braucht die Toolchain (`rustup toolchain install 1.95
# --profile minimal`), deshalb nicht in ci; eigenes Zielverzeichnis.
MSRV ?= $(shell sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
msrv:
	$(CARGO) +$(MSRV) check --workspace --all-targets --target-dir target/msrv

# H3: Messungen (Speicher, Start, Zeit je Bild, Skinwechsel; Bibliothek und Playlist mit
# 50 000 Titeln). Release-Bau, jeder Fall in einem eigenen Prozess (Speicherwerte ohne
# Reste des vorigen Falls); Ergebnis auch in target/bench/results.txt (angehängt). Nicht in ci.
BENCH_CASES ?= bench_a_skin_1x bench_a_skin_2x bench_a_skin_4x bench_b_library_50k \
  bench_b_playlist_50k bench_c_acs4_start bench_c_acs4_layouts bench_d_storage
bench:
	$(CARGO) test -q --release -p jamplayer --no-run
	@set -e; for c in $(BENCH_CASES); do \
	  $(CARGO) test -q --release -p jamplayer --bin jamplayer -- --ignored --nocapture \
	    --exact skinwin::bench::$$c; \
	done

clean:
	$(CARGO) clean
	rm -rf dist build

# Alte Ausgaben von Build-Skripten entfernen (Ordner je Hash in target/debug/build, die cargo nie
# aufräumt; nach vielen Testläufen > 100 GB). Nur Ordner, die seit STALE_MIN Minuten unbenutzt sind;
# ein laufender Bau bleibt unberührt.
STALE_MIN ?= 180
.PHONY: clean-stale
clean-stale:
	@if [ -d target/debug/build ]; then \
	  find target/debug/build -mindepth 2 -maxdepth 2 -type d -mmin +$(STALE_MIN) -exec rm -rf {} + ; fi
	@du -sh target 2> /dev/null || true

container-image:
	$(CONTAINER) build -t $(IMAGE) -f Containerfile .

container-ci: container-image
	$(CONTAINER) run --rm -v $(CURDIR):/src:Z -w /src $(IMAGE) make ci

dist-build:
	$(CARGO) build --workspace --profile dist --locked

# F1: Player und Skin-Editor als getrennte Pakete (je .deb und AppImage)
deb: dist-build themes
	BINDIR=$(DIST_BINDIR) packaging/deb/build-deb.sh player
	BINDIR=$(DIST_BINDIR) packaging/deb/build-deb.sh editor

appimage: dist-build themes
	BINDIR=$(DIST_BINDIR) packaging/appimage/build-appimage.sh player
	BINDIR=$(DIST_BINDIR) packaging/appimage/build-appimage.sh editor

dist: deb appimage
	packaging/check-dist.sh
	# nur die Pakete der aktuellen Version (ältere in dist/ bleiben außen vor, F7)
	# N3: der mitgelieferte Skin zusätzlich als eigene Datei JAMDark-<version>.jamps
	v=$$(packaging/common/version.sh) && \
	  install -m644 $(THEMES_OUT)/JAMDark.jamps dist/JAMDark-$$v.jamps && cd dist && \
	  sha256sum *_$$v-*.deb *-$$v-*.AppImage JAMDark-$$v.jamps > SHA256SUMS && cat SHA256SUMS

# --- Referenzumgebung des Spec-Teams (AIMP unter Wine), siehe docs/cleanroom/REFERENZUMGEBUNG.md
REF_IMAGE ?= jam-spec-ref
REF_DPI ?= 96
REF_MODE ?= aimp
.PHONY: spec-ref-image spec-ref-run spec-ref-chroot-setup spec-ref-chroot-run spec-ref-chroot-stop
spec-ref-image:
	$(CONTAINER) build -t $(REF_IMAGE) -f containers/spec-reference/Containerfile containers/spec-reference

spec-ref-run: spec-ref-image
	mkdir -p spec-ref
	$(CONTAINER) run --rm -it --name jam-spec-ref -p 127.0.0.1:5900:5900 -e REF_DPI=$(REF_DPI) \
		-v $(CURDIR)/spec-ref:/ref:Z $(REF_IMAGE) run.sh $(REF_MODE)

# Variante ohne OCI-Laufzeit (z. B. in Sandboxes ohne CAP_SYS_ADMIN): unshare + chroot
spec-ref-chroot-setup:
	containers/spec-reference/chroot.sh bootstrap
	containers/spec-reference/chroot.sh build

spec-ref-chroot-run:
	REF_DPI=$(REF_DPI) containers/spec-reference/chroot.sh run $(REF_MODE)

spec-ref-chroot-stop:
	containers/spec-reference/chroot.sh stop

# Lokaler Kompatibilitätstest des Skin-Lesers gegen fremde Skins (nur lokal, nicht in ci);
# je Skin skin-dump --verify und skin-dump --roundtrip (Rundreise nach ACS5):
#   make skin-compat SKINS=/pfad/zu/testdata/thirdparty/skins
SKINS ?= testdata/thirdparty/skins
.PHONY: skin-compat
skin-compat:
	cargo build --release -p jam-skin-format --example skin-dump
	@find "$(SKINS)" -type f -iname '*.acs[2345]' -print0 | sort -z | \
	  { ok=0; bad=0; rok=0; rbad=0; while IFS= read -r -d '' f; do \
	    if target/release/examples/skin-dump "$$f" --verify > /dev/null 2>&1; then ok=$$((ok+1)); \
	    else bad=$$((bad+1)); echo "FEHLER: $$f"; fi; \
	    if target/release/examples/skin-dump "$$f" --roundtrip > /dev/null 2>&1; then rok=$$((rok+1)); \
	    else rbad=$$((rbad+1)); echo "FEHLER (Rundreise): $$f"; fi; done; \
	    echo "skin-compat: $$ok ok, $$bad fehlerhaft"; \
	    echo "skin-compat (Rundreise): $$rok ok, $$rbad fehlerhaft"; \
	    [ $$bad -eq 0 ] && [ $$rbad -eq 0 ]; }

# Messung der Bibliotheksdatei (W7, Risiko R10): 10 000, 50 000 und 100 000 synthetische
# Einträge im Release-Build erzeugen, je in einem frischen Prozess laden und abfragen
BENCH_DIR ?= target/bench-library
.PHONY: bench-library
bench-library:
	$(CARGO) build --release -p jam-library --example library-bench
	@mkdir -p $(BENCH_DIR)
	@for n in 10000 50000 100000; do \
	  target/release/examples/library-bench gen $$n $(BENCH_DIR)/library-$$n.json || exit 1; \
	  target/release/examples/library-bench load $(BENCH_DIR)/library-$$n.json || exit 1; \
	done
	# N5 (BUG-085): Bedienung der Bibliothek im Player (eigenes Fenster und eingebettet)
	$(CARGO) test --release -p jamplayer --bin jamplayer -- --ignored --nocapture \
	  --test-threads=1 --exact skinwin::bench::bench_e_library_input
	$(CARGO) test --release -p jamplayer --bin jamplayer -- --ignored --nocapture \
	  --test-threads=1 --exact skinwin::bench::bench_f_library_files

# Werkzeuge für den Bildvergleich (Phase 5): skin-render, png-compare
.PHONY: skin-tools
skin-tools:
	cargo build --release -p jam-skin-engine --example skin-render
	cargo build --release -p jam-render --example png-compare
