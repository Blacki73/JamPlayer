#!/bin/sh
# Start unter Wayland ohne Bildschirm (BUG-010), Aufruf über `make test-wayland`.
# Startet weston mit dem headless-Backend auf einem eigenen Socket und führt die ignorierten
# Tests apps/jamplayer/tests/wayland.rs aus (optional nur die mit dem Filter $1). Ohne
# weston: Hinweis, übersprungen.
set -eu

CARGO=${CARGO:-cargo}

if ! command -v weston > /dev/null 2>&1; then
    echo "test-wayland: weston nicht gefunden – übersprungen (Paket weston, siehe Containerfile)"
    exit 0
fi

runtime=$(mktemp -d)
chmod 700 "$runtime"
socket="jam-wayland-$$"
# --use-pixman: echtes Bild (für weston-screenshooter), --debug: Bildschirmfotos erlaubt
XDG_RUNTIME_DIR="$runtime" weston --backend=headless-backend.so --socket="$socket" \
    --idle-time=0 --use-pixman --width=640 --height=480 --debug \
    > "$runtime/weston.log" 2>&1 &
weston_pid=$!
cleanup() {
    kill "$weston_pid" 2> /dev/null || true
    wait "$weston_pid" 2> /dev/null || true
    rm -rf "$runtime"
}
trap cleanup EXIT INT TERM

# warten, bis der Socket da ist
i=0
while [ ! -S "$runtime/$socket" ]; do
    i=$((i + 1))
    if [ "$i" -gt 100 ] || ! kill -0 "$weston_pid" 2> /dev/null; then
        echo "test-wayland: weston startet nicht" >&2
        cat "$runtime/weston.log" >&2
        exit 1
    fi
    sleep 0.1
done

shot=""
if command -v weston-screenshooter > /dev/null 2>&1; then
    shot=1
fi
# U7: mit privatem Session-Bus (Beenden über MPRIS im Smoke-Test), wenn vorhanden
bus=""
if command -v dbus-run-session > /dev/null 2>&1 && command -v dbus-send > /dev/null 2>&1; then
    bus="dbus-run-session --"
fi
# Optional: Testname als Filter (make smoke: nur der Smoke-Test). `--workspace` statt
# `-p jamplayer` wie in tools/ci-run.sh (gleiche Vereinheitlichung, kein Neubau; F5b)
# shellcheck disable=SC2086 # $bus bewusst getrennt
XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$socket" JAM_WL_SCREENSHOT="$shot" \
    $bus "$CARGO" test --workspace --test wayland -- --ignored --nocapture --test-threads=1 "$@"
