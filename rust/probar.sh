#!/bin/bash
# Uso: MODULOS=<node_modules con pglite y playwright-core> probar.sh <carpeta de salida>
cd "$(dirname "$0")" || exit 1
rm -f "$1/app.log"
E="$(cygpath -m "$LOCALAPPDATA")/respawn-target"
timeout 100 bash compilar.sh build -j 10 -p respawn --features prueba > "$1/c.log" 2>&1 || { echo "NO COMPILA O SIN TIEMPO"; grep -E '^(error|warning)' -A11 "$1/c.log" | head -80; exit 1; }
cp "$E/debug/respawn.exe" "$E/respawn-prueba.exe"
powershell -NoProfile -ExecutionPolicy Bypass -File pruebas/oculto.ps1 -Orden "node pruebas/app.js $E/respawn-prueba.exe $1/salida" -Registro "$1/app.log" -Segundos 95 > /dev/null
grep -v '^  ok ' "$1/app.log"
