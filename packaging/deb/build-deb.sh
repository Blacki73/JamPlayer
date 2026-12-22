#!/usr/bin/env bash
# Baut dist/jamplayer_<version>-<rev>_<arch>.deb aus den Binaries in target/dist.
# Benötigt: dpkg-deb, objdump (binutils), gzip. Keine root-Rechte nötig.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
common="$root/packaging/common"
bindir="${BINDIR:-$root/target/dist}"
outdir="${OUTDIR:-$root/dist}"
rev="${DEB_REVISION:-1}"
version="$("$common/version.sh")"
arch="$(dpkg --print-architecture)"
app_id="io.github.blacki73.JamPlayer"
bins=(jamplayer jam-skin-editor)

for b in "${bins[@]}"; do
  [[ -x "$bindir/$b" ]] || { echo "fehlt: $bindir/$b (zuerst 'make dist-build')" >&2; exit 1; }
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
pkg="$work/jamplayer"

install -Dm755 -t "$pkg/usr/bin" "${bins[@]/#/$bindir/}"
install -Dm644 -t "$pkg/usr/share/applications" \
  "$common/$app_id.desktop" "$common/$app_id.SkinEditor.desktop"
install -Dm644 "$common/icons/$app_id.svg" "$pkg/usr/share/icons/hicolor/scalable/apps/$app_id.svg"
# Rastergrößen (U1; aus dem SVG mit `make icons`, eingecheckt)
for n in 32 64 128 256; do
  install -Dm644 "$common/icons/hicolor/${n}x${n}/apps/$app_id.png" \
    "$pkg/usr/share/icons/hicolor/${n}x${n}/apps/$app_id.png"
done
install -Dm644 "$common/$app_id.metainfo.xml" "$pkg/usr/share/metainfo/$app_id.metainfo.xml"

doc="$pkg/usr/share/doc/jamplayer"
install -d "$doc"
cat > "$doc/copyright" <<COPY
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: JamPlayer
Source: https://github.com/Blacki73/JamPlayer

Files: *
Copyright: $(date +%Y) JamPlayer contributors
License: GPL-3.0-or-later
 On Debian systems, the full text of the GNU General Public License
 version 3 can be found in the file '/usr/share/common-licenses/GPL-3'.
COPY
cat > "$work/changelog" <<CL
jamplayer ($version-$rev) unstable; urgency=medium

  * Release $version. Siehe https://github.com/Blacki73/JamPlayer

 -- JamPlayer contributors <noreply@github.com>  $(date -R)
CL
gzip -9n -c "$work/changelog" > "$doc/changelog.Debian.gz"
chmod 644 "$doc"/*

glibc="$("$common/min-glibc.sh" "${bins[@]/#/$bindir/}")"
# Weitere Laufzeitbibliotheken aus den NEEDED-Einträgen der Binaries ableiten.
# Alternativen decken Debian 12 / Ubuntu 22.04 (libasound2) und Ubuntu 24.04+ / Debian 13 (libasound2t64) ab.
depends="libc6 (>= $glibc), libgcc-s1"
needed="$(objdump -p "${bins[@]/#/$bindir/}" | awk '/NEEDED/ {print $2}' | sort -u)"
while read -r lib; do
  case "$lib" in
    libc.so.6|libm.so.6|libdl.so.2|libpthread.so.0|librt.so.1|ld-linux*|libgcc_s.so.1|"") ;;
    libasound.so.2) depends="$depends, libasound2 | libasound2t64" ;;
    *) echo "unbekannte Laufzeitbibliothek $lib – Zuordnung in build-deb.sh ergänzen" >&2; exit 1 ;;
  esac
done <<< "$needed"
# Fenster (Skin-Oberfläche, Standard seit 0.2; winit/softbuffer) lädt seine Bibliotheken per
# dlopen, sie stehen also nicht in NEEDED: X11-Bibliotheken verlangt, Wayland empfohlen.
depends="$depends, libx11-6, libx11-xcb1, libxcursor1, libxrandr2, libxi6, libxkbcommon-x11-0, libxkbcommon0"
# Schriften wie die Referenzumgebung (skin-text.md §3): Liberation Sans als Ersatz der übrigen
# Familien, Tahoma aus fonts-wine, DejaVu als letzte Rückfallebene.
depends="$depends, fonts-liberation, fonts-wine, fonts-dejavu-core"
# U3: Dateiauswahl über das Portal (sonst zenity/kdialog), Dateiordner öffnen über xdg-open
# X4: Encoder des Konverters (FLAC, Ogg Vorbis, MP3, Opus); WAV schreibt JamPlayer selbst
# Y1: Zertifikate des Systems für HTTPS-Radio (rustls-native-certs)
recommends="libwayland-client0, xdg-desktop-portal, xdg-utils, flac, vorbis-tools, lame, opus-tools, ca-certificates"
suggests="zenity | kdialog"
size_kb="$(du -sk --exclude=DEBIAN "$pkg" | cut -f1)"

install -d "$pkg/DEBIAN"
cat > "$pkg/DEBIAN/control" <<CTRL
Package: jamplayer
Version: $version-$rev
Architecture: $arch
Maintainer: JamPlayer contributors <noreply@github.com>
Installed-Size: $size_kb
Depends: $depends
Recommends: $recommends
Suggests: $suggests
Section: sound
Priority: optional
Homepage: https://github.com/Blacki73/JamPlayer
Description: Skinnable audio player with skin editor
 JamPlayer is a skinnable audio player for Linux written in Rust,
 including its own skin/theme editor.
CTRL
(cd "$pkg" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$pkg/DEBIAN/md5sums"
chmod 644 "$pkg/DEBIAN/control" "$pkg/DEBIAN/md5sums"

mkdir -p "$outdir"
out="$outdir/jamplayer_${version}-${rev}_${arch}.deb"
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$out" >/dev/null
echo "$out (Depends: $depends)"
