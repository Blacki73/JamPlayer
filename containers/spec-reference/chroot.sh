#!/bin/sh
# Ersatz für podman, wenn die Umgebung keine OCI-Container erlaubt (kein CAP_SYS_ADMIN,
# /proc nicht neu einhängbar): Debian-Root-Dateisystem + unshare (User-/Mount-Namespace) + chroot.
# Aufruf: chroot.sh bootstrap | build | run [aimp|editor|shell] | stop | <befehl im chroot>
# Variablen: REF_ROOT (Rootfs, Vorgabe /var/lib/jam-spec-ref/rootfs), REF_DATA (Volume /ref,
#            Vorgabe ./spec-ref), REF_DPI.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=${REF_ROOT:-/var/lib/jam-spec-ref/rootfs}
if [ "${1:-}" = bootstrap ]; then
  # Rootfs aus dem offiziellen Debian-Image (podman nur zum Laden/Speichern, kein Container-Start).
  T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; mkdir -p "$ROOT"
  podman pull -q docker.io/library/debian:bookworm-slim >/dev/null
  podman save --format docker-archive -o "$T/img.tar" docker.io/library/debian:bookworm-slim
  tar -xf "$T/img.tar" -C "$T"
  python3 -I -c "import json,sys;print('\\n'.join(json.load(open(sys.argv[1]))[0]['Layers']))" "$T/manifest.json" |
    while read -r l; do tar -xf "$T/$l" -C "$ROOT" --no-same-owner; done
  echo "Rootfs angelegt: $ROOT"; exit 0
fi
if [ "${1:-}" = stop ]; then
  pkill -x x11vnc || true; pkill -x Xvfb || true
  set -- 'wineserver -k 2>/dev/null; true'
fi
DATA=$(mkdir -p "${REF_DATA:-spec-ref}" && cd "${REF_DATA:-spec-ref}" && pwd)
[ -d "$ROOT/etc" ] || { echo "Rootfs fehlt: $ROOT (siehe docs/cleanroom/REFERENZUMGEBUNG.md)"; exit 1; }
cp /etc/resolv.conf "$ROOT/etc/resolv.conf"
mkdir -p "$ROOT/ref" "$ROOT/usr/local/bin"
cp "$HERE/setup.sh" "$HERE/fetch.sh" "$HERE/run.sh" "$HERE/shot.sh" "$ROOT/usr/local/bin/"
chmod +x "$ROOT"/usr/local/bin/*.sh
# apt-Sandbox braucht Benutzer _apt (UID 42), der im Namespace nicht abgebildet ist.
mkdir -p "$ROOT/etc/apt/apt.conf.d"; echo 'APT::Sandbox::User "root";' > "$ROOT/etc/apt/apt.conf.d/99jam-sandbox"
if [ "${1:-run}" = build ]; then
  # Paketinstallation ohne neuen Namespace (voller UID-/GID-Bereich nötig für chown in dpkg);
  # /proc und /dev fehlen dabei, das genügt apt/dpkg.
  exec chroot "$ROOT" /usr/bin/env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/root LANG=C.UTF-8 \
    sh -c 'dpkg --configure -a; sh /usr/local/bin/setup.sh'
fi
case "${1:-run}" in
  run)   shift; CMD="run.sh ${1:-aimp}" ;;
  *)     CMD="$*" ;;
esac
exec unshare -Urm --fork sh -c "
  set -e
  for d in proc sys dev; do mount --rbind /\$d '$ROOT'/\$d; done
  mount --bind '$DATA' '$ROOT/ref'
  exec chroot '$ROOT' /usr/bin/env -i PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
    HOME=/root WINEDEBUG=-all WINEPREFIX=/ref/wineprefix WINEARCH=win64 DISPLAY=:99 \
    REF_DPI=${REF_DPI:-96} LANG=C.UTF-8 sh -c '$CMD'
"
