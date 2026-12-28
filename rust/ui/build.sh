#!/usr/bin/env bash
# Builds the screens into a folder with an index.html. Usage: CSS=folder bash rust/ui/build.sh OUT
# Needs wasm-bindgen of the version in Cargo.lock on the PATH, and `npm run build-ui` for the CSS.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) out=$(realpath -m "$1") css=${CSS:?folder with timbre.css, icons.css and fonts}
target=${CARGO_TARGET_DIR:-$here/target}
# Without these newer features, web views from before 2022 can show the screens too
export RUSTFLAGS="-Ctarget-cpu=mvp -Ctarget-feature=+bulk-memory,+mutable-globals,+sign-ext,+nontrapping-fptoint"
cargo build --locked --release --manifest-path "$here/Cargo.toml" --target wasm32-unknown-unknown --target-dir "$target"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" "$target/wasm32-unknown-unknown/release/timbre-ui.wasm"
cp -r "$css/timbre.css" "$css/icons.css" "$css/fonts" "$out/"
cat > "$out/index.html" <<'H'
<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Timbre</title><link rel="stylesheet" href="icons.css"><link rel="stylesheet" href="timbre.css"></head>
<body data-theme="Dark"><div id="app"><div id="main"></div></div>
<script type="module" src="start.js"></script></body></html>
H
echo 'import start from "./timbre-ui.js"; start();' > "$out/start.js"
ls -l "$out"/*.wasm
