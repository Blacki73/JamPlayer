#!/usr/bin/env bash
# Baut ein AppImage aus den Binaries in target/dist (F1: Player und Skin-Editor getrennt):
#   build-appimage.sh player   → dist/JamPlayer-<version>-<arch>.AppImage (nur jamplayer)
#   build-appimage.sh editor   → dist/JamSkinEditor-<version>-<arch>.AppImage (nur jam-skin-editor)
# Ohne Argument: player. Beide enthalten die Schriften der Referenzumgebung samt Lizenzen.
# Lädt appimagetool und den Type-2-Runtime gemäß tools.lock (SHA-256 geprüft) nach build/tools.
# Läuft ohne FUSE (APPIMAGE_EXTRACT_AND_RUN), also auch in Containern/CI.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
common="$root/packaging/common"
here="$root/packaging/appimage"
bindir="${BINDIR:-$root/target/dist}"
outdir="${OUTDIR:-$root/dist}"
tools="$root/build/tools"
version="$("$common/version.sh")"
arch="$(uname -m)"
icon_src="io.github.blacki73.JamPlayer"
case "${1:-player}" in
  player)
    app_id="io.github.blacki73.JamPlayer"; appname="JamPlayer"; bins=(jamplayer)
    apprun="$here/AppRun"; docname="jamplayer" ;;
  editor)
    # F5b: eigenes Symbol des Editors (Rückfrage 375)
    app_id="io.github.blacki73.JamPlayer.SkinEditor"; icon_src="$app_id"; appname="JamSkinEditor"; bins=(jam-skin-editor)
    apprun="$here/AppRun.skin-editor"; docname="jamplayer-skin-editor" ;;
  *) echo "Aufruf: $0 [player|editor]" >&2; exit 2 ;;
esac

[[ "$arch" == x86_64 ]] || { echo "AppImage-Bau derzeit nur für x86_64 (tools.lock)" >&2; exit 1; }
for b in "${bins[@]}"; do
  [[ -x "$bindir/$b" ]] || { echo "fehlt: $bindir/$b (zuerst 'make dist-build')" >&2; exit 1; }
done

fetch() { # name url sha256 -> Pfad
  local name="$1" url="$2" sum="$3" dir="$tools/${3:0:16}"
  if [[ ! -f "$dir/$name" ]]; then
    mkdir -p "$dir"
    curl -fsSL --retry 3 -o "$dir/$name.part" "$url"
    echo "$sum  $dir/$name.part" | sha256sum -c --quiet - >&2
    mv "$dir/$name.part" "$dir/$name"
  fi
  echo "$sum  $dir/$name" | sha256sum -c --quiet - >&2
  chmod +x "$dir/$name"
  echo "$dir/$name"
}
declare -A tool
while read -r name url sum; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  tool[$name]="$(fetch "$name" "$url" "$sum")"
done < "$here/tools.lock"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
appdir="$work/$appname.AppDir"

install -Dm755 -t "$appdir/usr/bin" "${bins[@]/#/$bindir/}"
install -Dm755 "$apprun" "$appdir/AppRun"
install -Dm644 "$common/$app_id.desktop" "$appdir/$app_id.desktop"
install -Dm644 -t "$appdir/usr/share/applications" "$common/$app_id.desktop"
# Symbol: vorerst das JamPlayer-Symbol, beim Editor unter dessen App-ID (Rückfrage 375)
install -Dm644 "$common/icons/$icon_src.svg" "$appdir/$app_id.svg"
install -Dm644 "$common/icons/$icon_src.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/$app_id.svg"
# Rastergrößen (U1; aus dem SVG mit `make icons`, eingecheckt)
for n in 32 64 128 256; do
  install -Dm644 "$common/icons/hicolor/${n}x${n}/apps/$icon_src.png" \
    "$appdir/usr/share/icons/hicolor/${n}x${n}/apps/$app_id.png"
done
install -Dm644 "$common/$app_id.metainfo.xml" "$appdir/usr/share/metainfo/$app_id.appdata.xml"
# J1: Dateityp .jamps (nur Player)
[[ -f "$common/$app_id.mime.xml" ]] && install -Dm644 "$common/$app_id.mime.xml" "$appdir/usr/share/mime/packages/$app_id.xml"
install -Dm644 "$root/LICENSE" "$appdir/usr/share/doc/$docname/LICENSE"
# Player: hineingebundene MPL-2.0-Bibliotheken (symphonia, symphonia-opus; Entscheidung 386)
if [[ "$appname" == JamPlayer ]]; then
  install -Dm644 "$common/licenses/THIRD-PARTY.txt" "$appdir/usr/share/doc/$docname/THIRD-PARTY"
  install -Dm644 "$common/licenses/MPL-2.0.txt" "$appdir/usr/share/doc/$docname/MPL-2.0"
  # J3: mitgelieferte Skins (make themes) und Lizenz der eingebetteten Schrift
  themes="${THEMES:-$root/target/themes}"
  skins=("$themes"/*.jamps)
  [[ -f "${skins[0]}" ]] || { echo "fehlt: $themes/*.jamps (zuerst 'make themes')" >&2; exit 1; }
  install -Dm644 -t "$appdir/usr/share/jamplayer/skins" "${skins[@]}"
  install -Dm644 "$root/themes/jamdark/fonts/OFL.txt" "$appdir/usr/share/doc/$docname/OFL-1.1-NotoSans"
fi
# BUG-120: Selawik (Ersatz für Segoe UI, SIL OFL 1.1) ist in beide Programme gebunden
install -Dm644 "$root/assets/fonts/selawik/OFL.txt" "$appdir/usr/share/doc/$docname/OFL-1.1-Selawik"
# F7: Urhebervermerke und Lizenztexte aller hineingebundenen Crates (tools/third-party.py)
install -Dm644 "$common/licenses/THIRD-PARTY-LICENSES-${bins[0]}.txt" \
  "$appdir/usr/share/doc/$docname/THIRD-PARTY-LICENSES"
ln -s "$app_id.svg" "$appdir/.DirIcon"

# Schriften wie die Referenzumgebung (skin-text.md §3) aus den Paketen des Bau-Rechners
# mitliefern: fonts-liberation, fonts-dejavu-core, Tahoma aus fonts-wine (je mit Lizenz).
fonts="$appdir/usr/share/fonts"
bundle_font() { # paket verzeichnis muster...
  local pkg="$1" src="$2"; shift 2
  local found=0 f
  for f in "$@"; do
    for p in "$src"/$f; do
      [[ -f "$p" ]] || continue
      install -Dm644 "$p" "$fonts/$pkg/$(basename "$p")"
      found=1
    done
  done
  [[ $found -eq 1 ]] || { echo "Schriften fehlen: $pkg ($src), Paket installieren" >&2; exit 1; }
  if [[ -f "/usr/share/doc/$pkg/copyright" ]]; then
    install -Dm644 "/usr/share/doc/$pkg/copyright" "$fonts/$pkg/copyright"
  fi
}
bundle_font fonts-liberation /usr/share/fonts/truetype/liberation 'LiberationSans-*.ttf'
bundle_font fonts-dejavu-core /usr/share/fonts/truetype/dejavu 'DejaVuSans*.ttf'
bundle_font fonts-wine /usr/share/wine/fonts tahoma.ttf tahomabd.ttf

mkdir -p "$outdir"
out="$outdir/${appname}-${version}-${arch}.AppImage"
rm -f "$out"
APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$arch" VERSION="$version" \
  "${tool[appimagetool-x86_64.AppImage]}" --no-appstream \
  --runtime-file "${tool[runtime-x86_64]}" \
  "$appdir" "$out" >"$work/appimagetool.log" 2>&1 \
  || { cat "$work/appimagetool.log" >&2; exit 1; }
glibc="$("$common/min-glibc.sh" "${bins[@]/#/$bindir/}")"
echo "$out (benötigt glibc >= $glibc)"
