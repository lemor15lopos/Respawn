#!/bin/bash
# bash web/crear_web.sh 19 [carpeta]: monta la web, lista para publicar
V=${1:?falta la versión}; cd "$(dirname "$0")/.."; D=${2:-../web}
L="$(cygpath -m "$LOCALAPPDATA")"; H="$L/worker-build"; export CARGO_TARGET_DIR="$L/respawn-web"; O="$CARGO_TARGET_DIR/wasm32-unknown-unknown"
bash compilar.sh build -j "${HILOS:-10}" --profile web -p respawn_web --target wasm32-unknown-unknown || exit 1
bash compilar.sh rustc --release -p limpia --target wasm32-unknown-unknown --crate-type cdylib || exit 1
mkdir -p "$D"
"$H/wasm-bindgen-x86_64-pc-windows-msvc-0.2.131/wasm-bindgen.exe" "$O/web/respawn_web.wasm" --target web --no-typescript --out-dir "$D" --out-name respawn || exit 1
# Con --all-features, Chrome no lo carga
"$H/wasm-opt-x86_64-windows-134.a/bin/wasm-opt.exe" -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue "$D/respawn_bg.wasm" -o "$D/respawn.wasm" || exit 1
rm "$D/respawn_bg.wasm"; sed -i 's/respawn_bg\.wasm/respawn.wasm/' "$D/respawn.js"
cp web/estatico/* "$D/"; cp "$O/release/limpia.wasm" "$D/"; sed -i "s/VER/$V/g" "$D/index.html" "$D/sw.js"
ls -la "$D"
