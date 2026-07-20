#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(dirname "$SCRIPT_DIR")"
CRATE="$ROOT/crates/flare-compiler"
OUT="$ROOT/packages/compiler-wasm"

echo "Building Flare compiler for WASM..."
echo "Target: wasm32-unknown-unknown"
echo "Output: $OUT"

if ! command -v wasm-pack &>/dev/null; then
	echo "Installing wasm-pack..."
	cargo install wasm-pack
fi

cd "$CRATE"
wasm-pack build \
	--target web \
	--out-dir "$OUT" \
	--out-name "flare_compiler" \
	--no-pack \
	.

rm -f "$OUT/.gitignore" "$OUT/package.json"

echo "WASM build complete!"
echo "Output files:"
ls -la "$OUT"/*.wasm "$OUT"/*.js "$OUT"/*.ts 2>/dev/null
