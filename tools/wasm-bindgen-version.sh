#!/usr/bin/env bash
# Prints the `wasm-bindgen` library version locked in Cargo.lock (e.g.
# 0.2.108). The wasm-bindgen CLI must equal it exactly, so every installer
# derives the CLI version from here instead of writing it down.
# Usage: tools/wasm-bindgen-version.sh [path/to/Cargo.lock]
set -euo pipefail
lock="${1:-$(dirname "$0")/../Cargo.lock}"
ver=$(awk '
    $0 == "[[package]]" { name = ""; next }
    $1 == "name" { gsub(/"/, "", $3); name = $3; next }
    $1 == "version" && name == "wasm-bindgen" { gsub(/"/, "", $3); print $3; exit }
' "$lock")
if [ -z "$ver" ]; then
    echo "ERROR: no wasm-bindgen package in $lock" >&2
    exit 1
fi
printf '%s\n' "$ver"
