# JamPlayer – zentraler Einstieg für Build und Tests (siehe BUILD.md)
SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO ?= cargo
CONTAINER ?= podman
IMAGE ?= jamplayer-build
# Oberflächentexte der Tests auf Deutsch (V5: die Sprache folgt sonst LANG; C gilt als Deutsch)
test test-gui test-desktop test-wayland test-skin-scripts smoke: export LANG := C.UTF-8
test test-gui test-desktop test-wayland test-skin-scripts smoke: export LC_ALL :=
test test-gui test-desktop test-wayland test-skin-scripts smoke: export LC_MESSAGES :=

# Pakete: target/dist enthält die gestrippten Release-Binaries
DIST_BINDIR := target/dist

.PHONY: icons dist-build deb appimage dist all build release test test-formats test-gui test-desktop test-skin-scripts smoke test-wayland check fmt fmt-check clippy lint run editor doc clean ci container-image container-ci

all: build

build:
	$(CARGO) build --workspace

release:
	$(CARGO) build --workspace --release

# Programmsymbol als PNG (hicolor 32–256, Fensterbild) aus dem SVG neu erzeugen (U1); die
# Dateien sind eingecheckt, der Test von jam-icons prüft, dass sie aktuell sind
icons:
	$(CARGO) run -q -p jam-icons -- packaging/common/icons

# BUG-021: Befehle mit Xvfb, dbus-run-session oder weston laufen unter `jam-reap`, das die
# dabei verwaisten Prozesse erntet (im Container räumt PID 1 sonst nicht ab).
REAP = $(CARGO) run -q -p jam-reap --

test:
	$(CARGO) test --workspace

# Formattests mit selbst erzeugten Dateien (benötigt flac, oggenc, lame, wavpack, ttaenc, mac,
# mpcenc, ffmpeg, opusenc – siehe Containerfile); zusätzlich ohne Opus (Feature abgeschaltet)
test-formats:
	$(CARGO) test -p jam-audio --test formats --test lossless --test lossy -- --ignored
	$(CARGO) test -p jam-audio --no-default-features --test lossy -- --ignored opus

# Smoke-Test der Skin-Oberfläche unter Xvfb (Testversion T1; benötigt xvfb – siehe Containerfile),
# danach der Skin-Editor (Z1) auf einem größeren Bildschirm.
# Ohne xvfb-run wird er mit Hinweis übersprungen.
test-gui:
	@if command -v xvfb-run > /dev/null 2>&1; then \
	  $(REAP) xvfb-run -a -s "-screen 0 640x480x24" \
	    $(CARGO) test -p jamplayer --test gui -- --ignored --nocapture --test-threads=1 && \
	  $(REAP) xvfb-run -a -s "-screen 0 1280x1024x24" \
	    $(CARGO) test -p jam-skin-editor --test gui -- --ignored --nocapture --test-threads=1; \
	else \
	  echo "test-gui: xvfb-run nicht gefunden – übersprungen (Paket xvfb, siehe Containerfile)"; \
	fi

# Desktop-Einbindung (U1): MPRIS per playerctl, eine Instanz, Fensterbild – mit privatem
# Session-Bus (dbus-run-session) unter Xvfb; ohne die Werkzeuge übersprungen (siehe Containerfile).
test-desktop:
	@if command -v xvfb-run > /dev/null 2>&1 && command -v dbus-run-session > /dev/null 2>&1 \
	    && command -v playerctl > /dev/null 2>&1; then \
	  $(REAP) xvfb-run -a -s "-screen 0 640x480x24" dbus-run-session -- \
	    $(CARGO) test -p jamplayer --test desktop -- --ignored --nocapture --test-threads=1; \
	else \
	  echo "test-desktop: xvfb-run, dbus-run-session oder playerctl fehlt – übersprungen"; \
	fi

# Start unter Wayland ohne Bildschirm (weston headless, BUG-010); ohne weston übersprungen.
test-wayland:
	CARGO="$(CARGO)" $(REAP) tools/wayland-test.sh

# T7: Smoke-Test der Testversion unter Xvfb (eigener Testskin, erzeugte WAVs, Klicks per XTEST;
# Exit-Code, Skriptfehler, Sitzung). Optional SMOKE_SKINS wie bei test-skin-scripts.
smoke:
	CARGO="$(CARGO)" SMOKE_SKINS="$(SMOKE_SKINS)" $(REAP) tools/smoke-test.sh

# T6: Skripte im Betrieb unter Xvfb ohne Laufzeitfehler (nur lokal, nicht in ci). Fremde
# Skins liegen nicht im Repo; Pfade durch `:` getrennt, ohne SMOKE_SKINS der eigene Testskin:
#   make test-skin-scripts SMOKE_SKINS=/pfad/a.acs5:/pfad/b.acs4
SMOKE_SKINS ?=
test-skin-scripts:
	@if command -v xvfb-run > /dev/null 2>&1; then \
	  JAM_SMOKE_SKINS="$(SMOKE_SKINS)" $(REAP) xvfb-run -a -s "-screen 0 1280x1024x24" \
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

ci: fmt-check clippy test test-formats test-gui test-wayland test-desktop

clean:
	$(CARGO) clean
	rm -rf dist build

container-image:
	$(CONTAINER) build -t $(IMAGE) -f Containerfile .

container-ci: container-image
	$(CONTAINER) run --rm -v $(CURDIR):/src:Z -w /src $(IMAGE) make ci

dist-build:
	$(CARGO) build --workspace --profile dist --locked

# F1: Player und Skin-Editor als getrennte Pakete (je .deb und AppImage)
deb: dist-build
	BINDIR=$(DIST_BINDIR) packaging/deb/build-deb.sh player
	BINDIR=$(DIST_BINDIR) packaging/deb/build-deb.sh editor

appimage: dist-build
	BINDIR=$(DIST_BINDIR) packaging/appimage/build-appimage.sh player
	BINDIR=$(DIST_BINDIR) packaging/appimage/build-appimage.sh editor

dist: deb appimage
	packaging/check-dist.sh
	cd dist && sha256sum *.deb *.AppImage > SHA256SUMS && cat SHA256SUMS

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

# Werkzeuge für den Bildvergleich (Phase 5): skin-render, png-compare
.PHONY: skin-tools
skin-tools:
	cargo build --release -p jam-skin-engine --example skin-render
	cargo build --release -p jam-render --example png-compare
