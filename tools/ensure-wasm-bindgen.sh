#!/usr/bin/env bash
# Makes sure the installed wasm-bindgen CLI equals the wasm-bindgen library
# version in Cargo.lock, installing the matching one when it differs (a skew
# builds a bundle that fails to load at runtime). Prefers cargo-binstall.
# Usage: tools/ensure-wasm-bindgen.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
want=$("$here/wasm-bindgen-version.sh")
have=$(wasm-bindgen --version 2>/dev/null || true)
if [ "$have" = "wasm-bindgen $want" ]; then
    exit 0
fi
echo "Installing wasm-bindgen-cli@$want (found: ${have:-none})..." >&2
if command -v cargo-binstall >/dev/null 2>&1; then
    cargo binstall -y --force "wasm-bindgen-cli@$want"
else
    cargo install "wasm-bindgen-cli@$want" --locked --force
fi
