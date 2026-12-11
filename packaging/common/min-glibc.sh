#!/usr/bin/env bash
# Ermittelt die höchste von den übergebenen ELF-Dateien benötigte glibc-Symbolversion.
set -euo pipefail
objdump -T "$@" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -n1
