# JamPlayer – zentraler Einstieg für Build und Tests (siehe BUILD.md)
SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO ?= cargo
CONTAINER ?= podman
IMAGE ?= jamplayer-build

.PHONY: all build release test check fmt fmt-check clippy lint run editor doc clean ci container-image container-ci

all: build

build:
	$(CARGO) build --workspace

release:
	$(CARGO) build --workspace --release

test:
	$(CARGO) test --workspace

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

ci: fmt-check clippy test

clean:
	$(CARGO) clean

container-image:
	$(CONTAINER) build -t $(IMAGE) -f Containerfile .

container-ci: container-image
	$(CONTAINER) run --rm -v $(CURDIR):/src:Z -w /src $(IMAGE) make ci
