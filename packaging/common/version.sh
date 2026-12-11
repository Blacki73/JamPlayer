#!/usr/bin/env bash
# Gibt die Workspace-Version aus Cargo.toml aus.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p}' "$root/Cargo.toml"
