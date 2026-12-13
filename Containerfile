# Build-/Testumgebung für JamPlayer.
# Regel (AGENT.md): Jedes auf dem System installierte Paket wird hier nachgetragen.
FROM docker.io/library/rust:1-bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
        make \
        pkg-config \
        binutils \
        ca-certificates \
        curl \
        file \
        libasound2-dev \
        flac \
        fonts-dejavu-core \
        fonts-liberation \
        fonts-wine \
        vorbis-tools \
        lame \
    && rm -rf /var/lib/apt/lists/*

# binutils/curl/file: Paketbau (.deb via dpkg-deb, AppImage via appimagetool).
# libasound2-dev: ALSA-Ausgabe (cpal, jam-audio).
# flac/vorbis-tools/lame: erzeugen Testdateien für `make test-formats` (nur Test, nicht im Paket).
# Geplant:
#   libpipewire-0.3-dev – optionales PipeWire-Backend (cpal-Feature „pipewire“)
#   libxkbcommon-dev, libwayland-dev – Fenster/Eingabe (winit, Phase 3/5)

RUN rustup component add rustfmt clippy
WORKDIR /src
CMD ["make", "ci"]
