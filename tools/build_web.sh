#!/bin/sh
# Builds the browser version into dist/web.
# Needs once: rustup target add wasm32-unknown-unknown
set -eu
cd "$(dirname "$0")/.."

cargo build --release --target wasm32-unknown-unknown --bin bulla-warfare

out=dist/web
mkdir -p "$out"
cp web/index.html web/bulla.js web/border.png "$out/"
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/bulla-warfare.wasm" "$out/"

# The loader scripts must match the crate versions in Cargo.lock.
crate_dir() {
    cargo metadata --format-version 1 | python3 -c '
import json, os, sys
packages = json.load(sys.stdin)["packages"]
print(os.path.dirname(next(p["manifest_path"] for p in packages if p["name"] == sys.argv[1])))
' "$1"
}
cp "$(crate_dir miniquad)/js/gl.js" "$(crate_dir quad-snd)/js/audio.js" "$out/"

# The upload file for a static host such as itch.io.
rm -f dist/bulla-web.zip
(cd "$out" && zip -q ../bulla-web.zip -- *)
ls -lh dist/bulla-web.zip
