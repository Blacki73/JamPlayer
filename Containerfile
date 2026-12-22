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
        opus-tools \
        xvfb \
        xauth \
        weston \
        libx11-xcb1 \
        libxcursor1 \
        libxrandr2 \
        libxi6 \
        libxkbcommon-x11-0 \
        dbus-daemon \
        dbus-bin \
        playerctl \
        bsdutils \
    && rm -rf /var/lib/apt/lists/*

# binutils/curl/file: Paketbau (.deb via dpkg-deb, AppImage via appimagetool).
# libasound2-dev: ALSA-Ausgabe (cpal, jam-audio).
# flac/vorbis-tools/lame: erzeugen Testdateien für `make test-formats`; seit X4 mit opus-tools
#   auch die Encoder des Konverters (Tests in jam-convert und GUI; im .deb als Recommends).
# xvfb/xauth: virtueller X-Server für `make test-gui` (Smoke-Test des Fensters, Testversion T1).
# weston: Wayland-Compositor ohne Bildschirm (headless) für `make test-wayland` (BUG-010).
# libx11-xcb1/libxcursor1/libxrandr2/libxi6/libxkbcommon-x11-0: Laufzeitbibliotheken, die winit
#   unter X11 per dlopen lädt (libX11 kommt mit xvfb). Zum Bauen sind keine -dev-Pakete nötig.
# dbus-daemon/dbus-bin/playerctl: privater Session-Bus (dbus-run-session), dbus-send/dbus-monitor
#   und playerctl für `make test-desktop` (MPRIS, eine Instanz; U1). bsdutils: `script` für die
#   Terminal-Oberfläche im selben Test (Pseudoterminal).
# Geplant:
#   libpipewire-0.3-dev – optionales PipeWire-Backend (cpal-Feature „pipewire“)

RUN rustup component add rustfmt clippy
WORKDIR /src
CMD ["make", "ci"]
