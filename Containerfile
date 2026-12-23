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
        wavpack \
        cmake \
        unzip \
        ffmpeg \
        musepack-tools \
    && rm -rf /var/lib/apt/lists/*

# Encoder für die Testdateien der verlustfreien Formate (F2, Rückfrage 381), nicht in Debian 12:
# ttaenc 3.4.1 (GPL-2) und mac 13.72 (Monkey's Audio, BSD-3, statisch) aus den Quellen.
RUN set -e; cd /tmp; \
    curl -fsSL -o tta.tgz \
        https://downloads.sourceforge.net/project/tta/tta/ttaenc-src/ttaenc-3.4.1-src.tgz; \
    echo "b2c9c8b015acc5864f082a0157f2e09c5117d1445321cb6178e925b448be3dc6  tta.tgz" | sha256sum -c; \
    tar xzf tta.tgz; make -C ttaenc-3.4.1-src; \
    install -m755 ttaenc-3.4.1-src/ttaenc /usr/local/bin/ttaenc; \
    curl -fsSL -o mac.zip https://monkeysaudio.com/files/MAC_1372_SDK.zip; \
    echo "7a26ff8e54c402a71111373df125bd4cdf0a9aec55bae3dbebe593740d28760c  mac.zip" | sha256sum -c; \
    mkdir mac; unzip -q mac.zip -d mac; \
    cmake -S mac -B mac/b -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED=OFF; \
    make -C mac/b -j"$(nproc)" macutil; install -m755 mac/b/mac /usr/local/bin/mac; \
    rm -rf /tmp/tta.tgz /tmp/ttaenc-3.4.1-src /tmp/mac.zip /tmp/mac

# binutils/curl/file: Paketbau (.deb via dpkg-deb, AppImage via appimagetool).
# libasound2-dev: ALSA-Ausgabe (cpal, jam-audio).
# flac/vorbis-tools/lame: erzeugen Testdateien für `make test-formats`; seit X4 mit opus-tools
#   auch die Encoder des Konverters (Tests in jam-convert und GUI; im .deb als Recommends).
#   Seit F5 prüfen `flac -t`/`flac -d` und `wvunpack -v`/`-r` die eingebauten Encoder
#   (FLAC, WavPack); `flac`, `wavpack` und `mac` bleiben wählbare externe Encoder.
# wavpack (BSD-3), dazu ttaenc/mac aus den Quellen (cmake, unzip zum Bauen): Testdateien für
#   WavPack, TTA und Monkey's Audio in `make test-formats` (F2).
# ffmpeg (nur Testwerkzeug: AC-3/E-AC-3/DTS kodieren, Matroska/MP4, Referenzdekoder; nicht im
#   Paket) und musepack-tools (mpcenc/mpcdec/mpcgain, LGPL/BSD): Testdateien der
#   verlustbehafteten Formate in `make test-formats` (F3, Rückfrage 389); opusdec aus
#   opus-tools ist Referenz für Opus.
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
