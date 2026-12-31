#!/usr/bin/env bash
# Prüft die Pakete in dist/ (F1, Aufruf über `make dist`):
# - beide AppImages melden ihre Version (`jamplayer <v>` bzw. `jam-skin-editor <v>`), das
#   Player-AppImage enthält kein `jam-skin-editor`, das Editor-AppImage keinen `jamplayer`,
#   beide enthalten die Schriften samt Lizenzen;
# - beide .deb: Inhalt (Programm, Desktop-Datei, Metainfo, Symbol), keine gemeinsamen Dateien,
#   Player `Suggests: jamplayer-skin-editor`, Editor ohne Abhängigkeit vom Player;
# - beide .deb zusammen installierbar (dpkg in ein leeres Wurzelverzeichnis, Abhängigkeiten
#   außer Acht);
# - min-glibc je Paket (aus den Programmen) = `libc6 (>= …)` im .deb;
# - F7: Lizenzhinweise – `THIRD-PARTY-LICENSES` in allen vier Paketen, die Liste der Crates
#   darin stimmt mit `cargo tree` des Programms überein (neu erzeugen: tools/third-party.py
#   write), MPL-2.0-Hinweis und -Text beim Player.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
common="$root/packaging/common"
outdir="${OUTDIR:-$root/dist}"
version="$("$common/version.sh")"
rev="${DEB_REVISION:-1}"
arch_deb="$(dpkg --print-architecture)"
arch="$(uname -m)"
player_ai="$outdir/JamPlayer-$version-$arch.AppImage"
editor_ai="$outdir/JamSkinEditor-$version-$arch.AppImage"
player_deb="$outdir/jamplayer_${version}-${rev}_${arch_deb}.deb"
editor_deb="$outdir/jamplayer-skin-editor_${version}-${rev}_${arch_deb}.deb"

fail() { echo "check-dist: $*" >&2; exit 1; }
for f in "$player_ai" "$editor_ai" "$player_deb" "$editor_deb"; do
  [[ -f "$f" ]] || fail "fehlt: $f"
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# --- Lizenzhinweise: Liste der Crates je Programm aktuell?
crates_of() { # programm → „name version“ je Zeile, sortiert
  (cd "$root" && cargo tree -p "$1" -e normal --prefix none --target x86_64-unknown-linux-gnu \
     --format '{p}') | sed 's/ (\*)//' | grep -v '(/' | awk 'NF {sub(/^v/, "", $2); print $1, $2}' \
     | sort -u
}
listed_in() { # datei → Crates aus dem Abschnitt „Bibliotheken“
  awk '/^Bibliotheken$/ {f=1; next} /^Lizenztexte$/ {f=0} f && /^[^ -]/ {print $1, $2}' "$1" | sort -u
}
for prog in jamplayer jam-skin-editor; do
  lic="$common/licenses/THIRD-PARTY-LICENSES-$prog.txt"
  [[ -f "$lic" ]] || fail "$lic fehlt (tools/third-party.py write)"
  diff <(crates_of "$prog") <(listed_in "$lic") > "$work/lic.diff" \
    || fail "Lizenzhinweise $prog veraltet (tools/third-party.py write): $(head -c 400 "$work/lic.diff")"
  grep -q '^MPL-2.0 *$\|Lizenz: .*MPL-2.0' "$lic" || [[ "$prog" != jamplayer ]] \
    || fail "Lizenzhinweise $prog ohne MPL-2.0-Bibliotheken"
  echo "check-dist: Lizenzhinweise $prog: $(listed_in "$lic" | wc -l) Crates, Liste aktuell"
done

# --- AppImages
check_appimage() { # datei programm anderes-programm
  local img="$1" prog="$2" other="$3" dir="$work/$2.ai" v
  v="$(APPIMAGE_EXTRACT_AND_RUN=1 "$img" --version 2>/dev/null | tail -n1)"
  local want="JAM|Player $version" # N1 (BUG-078): Anzeigename
  [[ "$prog" == jamplayer ]] || want="JAM|Player Skin Editor $version"
  [[ "$v" == "$want" ]] || fail "$(basename "$img") --version: „$v“ statt „$want“"
  mkdir -p "$dir"
  (cd "$dir" && "$img" --appimage-extract > /dev/null)
  local r="$dir/squashfs-root"
  [[ -x "$r/usr/bin/$prog" ]] || fail "$(basename "$img"): usr/bin/$prog fehlt"
  [[ ! -e "$r/usr/bin/$other" ]] || fail "$(basename "$img") enthält $other"
  [[ "$(ls "$r/usr/bin")" == "$prog" ]] || fail "$(basename "$img"): weitere Programme in usr/bin"
  # eigenes Symbol je Programm (F5b): Desktop-Symbol gleich dem SVG der App-ID
  local id
  id="$(sed -n 's/^Icon=//p' "$r"/*.desktop)"
  cmp -s "$r/$id.svg" "$common/icons/$id.svg" || fail "$(basename "$img"): Symbol $id.svg falsch"
  local pkg
  for pkg in fonts-liberation fonts-dejavu-core fonts-wine; do
    ls "$r/usr/share/fonts/$pkg/"*.ttf > /dev/null 2>&1 || fail "$(basename "$img"): Schriften $pkg fehlen"
    [[ -f "$r/usr/share/fonts/$pkg/copyright" ]] || fail "$(basename "$img"): Lizenz $pkg fehlt"
  done
  if [[ "$prog" == jamplayer ]]; then # MPL-2.0-Hinweis (symphonia, Entscheidung 386)
    for f in THIRD-PARTY MPL-2.0 OFL-1.1-NotoSans; do
      [[ -f "$r/usr/share/doc/jamplayer/$f" ]] || fail "$(basename "$img"): doc/$f fehlt"
    done
    # J1/J3: Dateityp .jamps, mitgelieferter Skin
    for f in "usr/share/mime/packages/$id.xml" usr/share/jamplayer/skins/JAMDark.jamps; do
      [[ -f "$r/$f" ]] || fail "$(basename "$img"): $f fehlt"
    done
  fi
  local docdir=jamplayer
  [[ "$prog" == jamplayer ]] || docdir=jamplayer-skin-editor
  # BUG-120: Lizenz der eingebundenen Schrift Selawik
  [[ -f "$r/usr/share/doc/$docdir/OFL-1.1-Selawik" ]] \
    || fail "$(basename "$img"): doc/OFL-1.1-Selawik fehlt"
  cmp -s "$r/usr/share/doc/$docdir/THIRD-PARTY-LICENSES" \
    "$common/licenses/THIRD-PARTY-LICENSES-$prog.txt" \
    || fail "$(basename "$img"): doc/THIRD-PARTY-LICENSES fehlt oder veraltet"
  local g
  g="$("$common/min-glibc.sh" "$r/usr/bin/$prog")"
  echo "check-dist: $(basename "$img"): $v, nur $prog, Schriften mit Lizenzen, glibc >= $g"
}
check_appimage "$player_ai" jamplayer jam-skin-editor
check_appimage "$editor_ai" jam-skin-editor jamplayer
grep -q -- '--skin-editor' "$work/jamplayer.ai/squashfs-root/AppRun" \
  && fail "AppRun des Players nennt noch --skin-editor"

# --- .deb
files() { dpkg-deb -c "$1" | awk '$1 !~ /^d/ {print $6}' | sort; }
field() { dpkg-deb -f "$1" "$2"; }
check_deb() { # datei paket programm app-id
  local deb="$1" pkg="$2" prog="$3" id="$4" list
  list="$(files "$deb")"
  [[ "$(field "$deb" Package)" == "$pkg" ]] || fail "$(basename "$deb"): Paketname"
  [[ "$(field "$deb" Version)" == "$version-$rev" ]] || fail "$(basename "$deb"): Version"
  for f in "./usr/bin/$prog" "./usr/share/applications/$id.desktop" \
           "./usr/share/metainfo/$id.metainfo.xml" \
           "./usr/share/icons/hicolor/scalable/apps/$id.svg" \
           "./usr/share/doc/$pkg/copyright" "./usr/share/doc/$pkg/changelog.Debian.gz"; do
    grep -qxF "$f" <<< "$list" || fail "$(basename "$deb"): $f fehlt"
  done
  [[ "$(grep -c '^\./usr/bin/' <<< "$list")" == 1 ]] || fail "$(basename "$deb"): weitere Programme"
  if [[ "$pkg" == jamplayer ]]; then # MPL-2.0-Hinweis (symphonia, Entscheidung 386); J1: MIME
    for f in "./usr/share/doc/$pkg/THIRD-PARTY" "./usr/share/doc/$pkg/MPL-2.0" \
             "./usr/share/mime/packages/$id.xml" "./usr/share/jamplayer/skins/JAMDark.jamps" \
             "./usr/share/doc/$pkg/OFL-1.1-NotoSans"; do
      grep -qxF "$f" <<< "$list" || fail "$(basename "$deb"): $f fehlt"
    done
  fi
  grep -qxF "./usr/share/doc/$pkg/THIRD-PARTY-LICENSES" <<< "$list" \
    || fail "$(basename "$deb"): THIRD-PARTY-LICENSES fehlt"
  # BUG-120: Lizenz der eingebundenen Schrift Selawik
  grep -qxF "./usr/share/doc/$pkg/OFL-1.1-Selawik" <<< "$list" \
    || fail "$(basename "$deb"): OFL-1.1-Selawik fehlt"
  mkdir -p "$work/$pkg.deb"
  dpkg-deb -x "$deb" "$work/$pkg.deb"
  # eigenes Symbol je Paket (F5b), auch die Rastergrößen
  cmp -s "$work/$pkg.deb/usr/share/icons/hicolor/scalable/apps/$id.svg" "$common/icons/$id.svg" \
    || fail "$(basename "$deb"): Symbol $id.svg falsch"
  cmp -s "$work/$pkg.deb/usr/share/icons/hicolor/64x64/apps/$id.png" \
    "$common/icons/hicolor/64x64/apps/$id.png" || fail "$(basename "$deb"): Symbol $id.png falsch"
  local g
  g="$("$common/min-glibc.sh" "$work/$pkg.deb/usr/bin/$prog")"
  field "$deb" Depends | grep -qF "libc6 (>= $g)" || fail "$(basename "$deb"): libc6 (>= $g) fehlt in Depends"
  echo "check-dist: $(basename "$deb"): $(wc -l <<< "$list") Dateien, glibc >= $g"
}
check_deb "$player_deb" jamplayer jamplayer io.github.blacki73.JamPlayer
check_deb "$editor_deb" jamplayer-skin-editor jam-skin-editor io.github.blacki73.JamPlayer.SkinEditor
field "$player_deb" Suggests | grep -qw jamplayer-skin-editor || fail "jamplayer: Suggests ohne jamplayer-skin-editor"
field "$player_deb" Suggests | grep -qw fluid-soundfont-gm || fail "jamplayer: Suggests ohne fluid-soundfont-gm"
for f in Depends Recommends Suggests Pre-Depends; do
  field "$editor_deb" "$f" | tr ',|' '\n\n' | grep -qx ' *jamplayer *' \
    && fail "jamplayer-skin-editor: $f nennt den Player"
done
common_files="$(comm -12 <(files "$player_deb") <(files "$editor_deb"))"
[[ -z "$common_files" ]] || fail "gemeinsame Dateien in beiden .deb: $common_files"

# beide zusammen installieren (leere Wurzel, eigene dpkg-Datenbank)
r="$work/root"
mkdir -p "$r/var/lib/dpkg/info" "$r/var/lib/dpkg/updates"
: > "$r/var/lib/dpkg/status"
dpkg --root="$r" --admindir="$r/var/lib/dpkg" --force-depends --force-not-root \
  --force-script-chrootless --log=/dev/null -i "$player_deb" "$editor_deb" > "$work/dpkg.log" 2>&1 \
  || { cat "$work/dpkg.log" >&2; fail "beide .deb zusammen nicht installierbar"; }
for p in jamplayer jamplayer-skin-editor; do
  dpkg-query --admindir="$r/var/lib/dpkg" -W -f='${Status}\n' "$p" | grep -q 'install ok installed' \
    || fail "$p nach dpkg -i nicht installiert"
done
echo "check-dist: beide .deb zusammen installiert (dpkg --root), keine gemeinsamen Dateien"
echo "check-dist: ok"
