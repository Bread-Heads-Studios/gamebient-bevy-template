#!/usr/bin/env bash
# Checks tools/wasm-bindgen-version.sh reads the wasm-bindgen library version
# from a Cargo.lock (not a neighbouring crate such as wasm-bindgen-futures),
# matches the `=` pin in Cargo.toml, and fails on a lock without it.
# Usage: tools/test_wasm_bindgen_version.sh
set -euo pipefail
cd "$(dirname "$0")/.."
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT

cat > "$T/Cargo.lock" <<'LOCK'
[[package]]
name = "wasm-bindgen-futures"
version = "0.4.58"

[[package]]
name = "wasm-bindgen"
version = "0.2.77"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "wasm-bindgen-macro"
version = "0.2.77"
LOCK
got=$(tools/wasm-bindgen-version.sh "$T/Cargo.lock")
[ "$got" = "0.2.77" ] || { echo "FAIL: expected 0.2.77, got '$got'" >&2; exit 1; }
echo "ok: reads the wasm-bindgen package, not its neighbours"

printf '[[package]]\nname = "serde"\nversion = "1.0.0"\n' > "$T/none.lock"
if tools/wasm-bindgen-version.sh "$T/none.lock" >/dev/null 2>&1; then
    echo "FAIL: a lock without wasm-bindgen must fail" >&2
    exit 1
fi
echo "ok: fails when wasm-bindgen is absent"

lock=$(tools/wasm-bindgen-version.sh)
pin=$(sed -n 's/^wasm-bindgen = { version = "=\([^"]*\)".*/\1/p' Cargo.toml)
if [ -n "$pin" ] && [ "$pin" != "$lock" ]; then
    echo "FAIL: Cargo.toml pins =$pin but Cargo.lock has $lock" >&2
    exit 1
fi
echo "ok: Cargo.toml pin and Cargo.lock agree ($lock)"
