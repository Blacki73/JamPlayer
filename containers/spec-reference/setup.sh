#!/bin/sh
# Einrichtung der Referenzumgebung (gemeinsam für Containerfile und chroot-Variante).
set -eu
export DEBIAN_FRONTEND=noninteractive
dpkg --add-architecture i386
apt-get update
apt-get install -y --no-install-recommends \
  wine wine64 wine32:i386 \
  xvfb x11vnc xdotool imagemagick openbox tesseract-ocr \
  fonts-dejavu-core fonts-liberation fonts-wine \
  unzip curl ca-certificates p7zip-full html2text \
  pulseaudio-utils alsa-utils
rm -rf /var/lib/apt/lists/*
