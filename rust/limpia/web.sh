#!/bin/bash
cd "$(dirname "$0")/.." && bash compilar.sh rustc --release -p limpia --target wasm32-unknown-unknown --crate-type cdylib && cp "$(cygpath "$LOCALAPPDATA")/respawn-target/wasm32-unknown-unknown/release/limpia.wasm" "${1:-../web}/limpia.wasm"
