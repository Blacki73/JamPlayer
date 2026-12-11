#!/bin/sh
# Startet einen virtuellen Bildschirm (VNC auf Port 5900) und AIMP.
# Aufruf: run.sh [aimp|editor|shell]
set -eu
fetch.sh
DPI_PCT=$(( REF_DPI * 100 / 96 ))
Xvfb :99 -screen 0 1600x1000x24 -dpi "$REF_DPI" & sleep 1
x11vnc -display :99 -forever -nopw -quiet -bg
A=/ref/aimp
if [ ! -d "$A" ]; then mkdir -p "$A" && unzip -q /ref/downloads/aimp_5.40.2731_w64_no-installer.zip -d "$A"; fi
wineboot -i >/dev/null 2>&1 || true
# Skalierung für Hi-DPI-Beobachtungen (LogPixels)
wine reg add 'HKCU\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d "$REF_DPI" /f >/dev/null 2>&1 || true
echo "Referenzumgebung bereit (DPI $REF_DPI = $DPI_PCT %). VNC: localhost:5900"
case "${1:-aimp}" in
  aimp)   exe=$(find "$A" -maxdepth 2 -iname 'aimp.exe' | head -1); exec wine "$exe" ;;
  editor) E=/ref/skineditor
          if [ ! -d "$E" ]; then mkdir -p "$E" && unzip -q /ref/downloads/aimp_se_5.40.1435_w64.zip -d "$E"; fi
          exe=$(find "$E" -maxdepth 2 -iname '*.exe' | head -1); exec wine "$exe" ;;
  *)      exec sh ;;
esac
