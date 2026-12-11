#!/bin/sh
# Bildschirmfoto des virtuellen Bildschirms nach /ref/shots/<name>.png
set -eu
mkdir -p /ref/shots
import -window root "/ref/shots/${1:-$(date +%Y%m%d-%H%M%S)}.png"
