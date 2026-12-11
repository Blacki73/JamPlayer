#!/bin/sh
# Lädt die offiziellen Downloads von aimp.ru nach /ref/downloads und prüft SHA-256.
set -eu
D=/ref/downloads; mkdir -p "$D"
get() { # name url sha256
  if [ ! -f "$D/$1" ]; then curl -fL --retry 3 -o "$D/$1.part" "$2" && mv "$D/$1.part" "$D/$1"; fi
  echo "$3  $D/$1" | sha256sum -c -
}
# AIMP 5.40.2731 x64 ohne Installer (Prüfsumme beim ersten Abruf am 2026-12-11 ermittelt;
# die Downloadseite nennt sie für diese Datei nicht).
get aimp_5.40.2731_w64_no-installer.zip "https://aimp.ru/?do=download.file&id=31" \
    46eefcf1aaf62b50aecc9fc31552775897f2b952918d2c13d677ca2d1cd7b681
# Skin Editor 5.40.1435 (Prüfsumme laut Downloadseite)
get aimp_se_5.40.1435_w64.zip "https://aimp.ru/?do=download.file&id=28" \
    a6ff51c14acd95ad800765b51b31c7302b3f35479865872b149d3a71aa3270bb
