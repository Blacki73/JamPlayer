#!/bin/sh
# Start unter Wayland ohne Bildschirm (BUG-010), Aufruf über `make test-wayland`.
# Startet weston mit dem headless-Backend auf einem eigenen Socket und führt den ignorierten
# Test apps/jamplayer/tests/wayland.rs aus. Ohne weston: Hinweis, übersprungen.
set -eu

CARGO=${CARGO:-cargo}

if ! command -v weston > /dev/null 2>&1; then
    echo "test-wayland: weston nicht gefunden – übersprungen (Paket weston, siehe Containerfile)"
    exit 0
fi

runtime=$(mktemp -d)
chmod 700 "$runtime"
socket="jam-wayland-$$"
XDG_RUNTIME_DIR="$runtime" weston --backend=headless-backend.so --socket="$socket" \
    --idle-time=0 > "$runtime/weston.log" 2>&1 &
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

XDG_RUNTIME_DIR="$runtime" WAYLAND_DISPLAY="$socket" \
    "$CARGO" test -p jamplayer --test wayland -- --ignored --nocapture
