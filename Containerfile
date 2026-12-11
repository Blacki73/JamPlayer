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
    && rm -rf /var/lib/apt/lists/*

# binutils/curl/file: Paketbau (.deb via dpkg-deb, AppImage via appimagetool).
# Geplant, sobald jam-audio/jam-render echte Backends bekommen (Phase 1/3):
#   libasound2-dev      – ALSA-Header für die Audioausgabe
#   libpipewire-0.3-dev – optionales PipeWire-Backend
#   libxkbcommon-dev, libwayland-dev – Fenster/Eingabe (winit)

RUN rustup component add rustfmt clippy
WORKDIR /src
CMD ["make", "ci"]
