# JamPlayer – zentraler Einstieg für Build und Tests (siehe BUILD.md)
SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO ?= cargo
CONTAINER ?= podman
IMAGE ?= jamplayer-build

# Pakete: target/dist enthält die gestrippten Release-Binaries
DIST_BINDIR := target/dist

.PHONY: dist-build deb appimage dist all build release test test-formats check fmt fmt-check clippy lint run editor doc clean ci container-image container-ci

all: build

build:
	$(CARGO) build --workspace

release:
	$(CARGO) build --workspace --release

test:
	$(CARGO) test --workspace

# Formattests mit selbst erzeugten Dateien (benötigt flac, oggenc, lame – siehe Containerfile)
test-formats:
	$(CARGO) test -p jam-audio --test formats -- --ignored

check:
	$(CARGO) check --workspace --all-targets

fmt:
	$(CARGO) fmt --all

fmt-check:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

lint: fmt-check clippy

run:
	$(CARGO) run -p jamplayer

editor:
	$(CARGO) run -p jam-skin-editor

doc:
	$(CARGO) doc --workspace --no-deps

ci: fmt-check clippy test test-formats

clean:
	$(CARGO) clean
	rm -rf dist build

container-image:
	$(CONTAINER) build -t $(IMAGE) -f Containerfile .

container-ci: container-image
	$(CONTAINER) run --rm -v $(CURDIR):/src:Z -w /src $(IMAGE) make ci

dist-build:
	$(CARGO) build --workspace --profile dist --locked

deb: dist-build
	BINDIR=$(DIST_BINDIR) packaging/deb/build-deb.sh

appimage: dist-build
	BINDIR=$(DIST_BINDIR) packaging/appimage/build-appimage.sh

dist: deb appimage
	cd dist && sha256sum *.deb *.AppImage > SHA256SUMS && cat SHA256SUMS

# Lokaler Kompatibilitätstest des Skin-Lesers gegen fremde Skins (nur lokal, nicht in ci):
#   make skin-compat SKINS=/pfad/zu/testdata/thirdparty/skins
SKINS ?= testdata/thirdparty/skins
.PHONY: skin-compat
skin-compat:
	cargo build --release -p jam-skin-format --example skin-dump
	@find "$(SKINS)" -type f -iname '*.acs[2345]' -print0 | sort -z | \
	  { ok=0; bad=0; while IFS= read -r -d '' f; do \
	    if target/release/examples/skin-dump "$$f" --verify > /dev/null 2>&1; then ok=$$((ok+1)); \
	    else bad=$$((bad+1)); echo "FEHLER: $$f"; fi; done; \
	    echo "skin-compat: $$ok ok, $$bad fehlerhaft"; [ $$bad -eq 0 ]; }
