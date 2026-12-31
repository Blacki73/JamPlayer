#!/usr/bin/env bash
# Baut ein .deb aus den Binaries in target/dist (F1: Player und Skin-Editor getrennt):
#   build-deb.sh player   → dist/jamplayer_<version>-<rev>_<arch>.deb (Suggests: jamplayer-skin-editor)
#   build-deb.sh editor   → dist/jamplayer-skin-editor_<version>-<rev>_<arch>.deb (ohne Player)
# Ohne Argument: player. Gemeinsame Dateien (Symbol) liegen unter der jeweiligen App-ID.
# Benötigt: dpkg-deb, objdump (binutils), gzip. Keine root-Rechte nötig.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
common="$root/packaging/common"
bindir="${BINDIR:-$root/target/dist}"
themes="${THEMES:-$root/target/themes}"
outdir="${OUTDIR:-$root/dist}"
rev="${DEB_REVISION:-1}"
version="$("$common/version.sh")"
arch="$(dpkg --print-architecture)"
icon_src="io.github.blacki73.JamPlayer"
case "${1:-player}" in
  player) package=jamplayer; app_id="io.github.blacki73.JamPlayer"; bins=(jamplayer) ;;
  # F5b: eigenes Symbol des Editors (Rückfrage 375)
  editor) package=jamplayer-skin-editor; app_id="io.github.blacki73.JamPlayer.SkinEditor"
          icon_src="$app_id"; bins=(jam-skin-editor) ;;
  *) echo "Aufruf: $0 [player|editor]" >&2; exit 2 ;;
esac

for b in "${bins[@]}"; do
  [[ -x "$bindir/$b" ]] || { echo "fehlt: $bindir/$b (zuerst 'make dist-build')" >&2; exit 1; }
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
pkg="$work/$package"

install -Dm755 -t "$pkg/usr/bin" "${bins[@]/#/$bindir/}"
install -Dm644 -t "$pkg/usr/share/applications" "$common/$app_id.desktop"
# Symbol: vorerst das JamPlayer-Symbol, beim Editor unter dessen App-ID (kein Dateikonflikt)
install -Dm644 "$common/icons/$icon_src.svg" "$pkg/usr/share/icons/hicolor/scalable/apps/$app_id.svg"
# Rastergrößen (U1; aus dem SVG mit `make icons`, eingecheckt)
for n in 32 64 128 256; do
  install -Dm644 "$common/icons/hicolor/${n}x${n}/apps/$icon_src.png" \
    "$pkg/usr/share/icons/hicolor/${n}x${n}/apps/$app_id.png"
done
install -Dm644 "$common/$app_id.metainfo.xml" "$pkg/usr/share/metainfo/$app_id.metainfo.xml"
if [[ "$package" == jamplayer ]]; then
  # J1: Dateityp .jamps (application/x-jamplayer-skin)
  install -Dm644 "$common/$app_id.mime.xml" "$pkg/usr/share/mime/packages/$app_id.xml"
  # J3: mitgelieferte Skins (make themes), theme-jamdark.md §6
  skins=("$themes"/*.jamps)
  [[ -f "${skins[0]}" ]] || { echo "fehlt: $themes/*.jamps (zuerst 'make themes')" >&2; exit 1; }
  install -Dm644 -t "$pkg/usr/share/jamplayer/skins" "${skins[@]}"
fi

doc="$pkg/usr/share/doc/$package"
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
# Player: symphonia/symphonia-opus (MPL-2.0) sind hineingebunden (Entscheidung 386) – Hinweis
# und Lizenztext; der Editor enthält keine MPL-Bestandteile
if [[ "$package" == jamplayer ]]; then
  {
    echo
    echo "Files: usr/bin/jamplayer"
    echo "Copyright: $(date +%Y) JamPlayer contributors"
    echo "           The Project Symphonia Developers"
    echo "License: GPL-3.0-or-later and MPL-2.0"
    echo "Comment: Hineingebunden sind die Rust-Bibliotheken symphonia* und symphonia-opus"
    echo " (MPL-2.0), siehe /usr/share/doc/$package/THIRD-PARTY."
    echo
    echo "License: MPL-2.0"
    sed -e 's/^$/./' -e 's/^/ /' "$common/licenses/MPL-2.0.txt"
  } >> "$doc/copyright"
  install -m644 "$common/licenses/THIRD-PARTY.txt" "$doc/THIRD-PARTY"
  install -m644 "$common/licenses/MPL-2.0.txt" "$doc/MPL-2.0"
  # J3: JAM Dark bettet Noto Sans ein (OFL-1.1, Lizenztext im Paket)
  {
    echo
    echo "Files: usr/share/jamplayer/skins/JAMDark.jamps"
    echo "Copyright: $(date +%Y) JamPlayer contributors"
    echo "           2010, 2012-2020 Google Inc.; 2015-2020 Google LLC (Noto Sans)"
    echo "License: GPL-3.0-or-later and OFL-1.1"
    echo "Comment: Eingebettete Schrift Noto Sans unter der SIL Open Font License 1.1,"
    echo " Lizenztext in /usr/share/doc/$package/OFL-1.1-NotoSans."
  } >> "$doc/copyright"
  install -m644 "$root/themes/jamdark/fonts/OFL.txt" "$doc/OFL-1.1-NotoSans"
fi
# BUG-120: Selawik (Ersatz für Segoe UI, SIL OFL 1.1) ist in beide Programme gebunden
{
  echo
  echo "Files: usr/bin/${bins[0]} (eingebundene Schrift Selawik)"
  echo "Copyright: 2015 Microsoft Corporation (Selawik)"
  echo "License: OFL-1.1"
  echo "Comment: Schrift Selawik (Ersatz für Segoe UI) unter der SIL Open Font License 1.1,"
  echo " Lizenztext in /usr/share/doc/$package/OFL-1.1-Selawik."
} >> "$doc/copyright"
install -m644 "$root/assets/fonts/selawik/OFL.txt" "$doc/OFL-1.1-Selawik"
# F7: Urhebervermerke und Lizenztexte aller hineingebundenen Crates (MIT, BSD, Apache-2.0,
# ISC, Zlib, MPL-2.0 …), erzeugt mit tools/third-party.py, geprüft von check-dist
{
  echo
  echo "Files: usr/bin/${bins[0]} (hineingebundene Rust-Bibliotheken)"
  echo "Copyright: siehe /usr/share/doc/$package/THIRD-PARTY-LICENSES"
  echo "License: MIT, BSD-3-Clause, Apache-2.0, ISC, Zlib, MPL-2.0 und weitere"
  echo " Urhebervermerke und vollständige Lizenztexte je Bibliothek in"
  echo " /usr/share/doc/$package/THIRD-PARTY-LICENSES."
} >> "$doc/copyright"
install -m644 "$common/licenses/THIRD-PARTY-LICENSES-${bins[0]}.txt" "$doc/THIRD-PARTY-LICENSES"
cat > "$work/changelog" <<CL
$package ($version-$rev) unstable; urgency=medium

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
if [[ $package == jamplayer ]]; then
  # U3: Dateiauswahl über das Portal (sonst zenity/kdialog), Dateiordner öffnen über xdg-open
  # X4: Encoder des Konverters (FLAC, Ogg Vorbis, MP3, Opus); WAV schreibt JamPlayer selbst
  # Y1: Zertifikate des Systems für HTTPS-Radio (rustls-native-certs)
  # F5: FLAC und WavPack schreibt der Konverter selbst; `flac`/`wavpack` nur noch als
  # wählbare externe Encoder (Suggests)
  recommends="libwayland-client0, xdg-desktop-portal, xdg-utils, vorbis-tools, lame, opus-tools, ca-certificates"
  # F1: der Skin-Editor ist ein eigenes Paket
  # F6c: SoundFont für MIDI (Antwort 396, automatisch aus /usr/share/sounds/sf2/)
  suggests="zenity | kdialog, jamplayer-skin-editor, flac, wavpack, fluid-soundfont-gm"
  section=sound
  description="Skinnable audio player
 JAM|Player is a skinnable audio player for Linux written in Rust. It shows
 AIMP-compatible skins (ACS3/ACS4/ACS5). The skin editor is available in the
 package jamplayer-skin-editor."
else
  # Dateiauswahl über das Portal (sonst zenity/kdialog); Zwischenablage über wl-clipboard,
  # xclip oder xsel (sonst nur innerhalb eines Fensters)
  recommends="libwayland-client0, xdg-desktop-portal, wl-clipboard | xclip | xsel"
  suggests="zenity | kdialog"
  section=graphics
  description="Skin editor for JAM|Player
 The JAM|Player skin editor opens AIMP-compatible skins (ACS5, ACS4, ACS3),
 shows structure, properties and resources with a live preview and edits
 them (properties, elements, forms, images, fonts, textures, scripts and
 bindings, copy and paste between skins, new skins from a template).
 Skins are saved as ACS5. The player itself is in the package jamplayer."
fi
size_kb="$(du -sk --exclude=DEBIAN "$pkg" | cut -f1)"

install -d "$pkg/DEBIAN"
cat > "$pkg/DEBIAN/control" <<CTRL
Package: $package
Version: $version-$rev
Architecture: $arch
Maintainer: JamPlayer contributors <noreply@github.com>
Installed-Size: $size_kb
Depends: $depends
Recommends: $recommends
Suggests: $suggests
Section: $section
Priority: optional
Homepage: https://github.com/Blacki73/JamPlayer
Description: $description
CTRL
(cd "$pkg" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$pkg/DEBIAN/md5sums"
chmod 644 "$pkg/DEBIAN/control" "$pkg/DEBIAN/md5sums"

mkdir -p "$outdir"
out="$outdir/${package}_${version}-${rev}_${arch}.deb"
dpkg-deb --root-owner-group -Zxz --build "$pkg" "$out" >/dev/null
echo "$out (Depends: $depends)"
