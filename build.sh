#!/usr/bin/env bash
# Builds the component, checks and tests the package and packs extrusion-kit.zip (without tests).
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/extrusion_kit.wasm -o extrusion-kit/extrusion-kit.wasm
"$CLI" plugin check extrusion-kit
"$CLI" plugin test extrusion-kit --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs extrusion-kit
rm -f extrusion-kit.zip
(cd extrusion-kit && zip -rq ../extrusion-kit.zip plugin.json extrusion-kit.wasm icons choices)
echo "done: extrusion-kit.zip"
