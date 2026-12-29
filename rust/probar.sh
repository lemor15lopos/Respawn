#!/bin/bash
# Uso: MODULOS=<node_modules con pglite y playwright-core> probar.sh <carpeta de salida>
cd "$(dirname "$0")" || exit 1
rm -f "$1"/app.log "$1"/paridad.log
E="$(cygpath -m "$LOCALAPPDATA")/respawn-target"
timeout 1500 bash compilar.sh build -j 10 -p respawn --features prueba > "$1/c.log" 2>&1 || { echo "NO COMPILA O SIN TIEMPO"; grep -E '^(error|warning)' -A11 "$1/c.log" | head -80; exit 1; }
cp "$E/debug/respawn.exe" "$E/respawn-prueba.exe"
n=0
for p in ${PARTES:-app comodo paridad llamadas mudo actualizar registro}; do
  n=$((n + 20))
  PUERTO=$((54980 + n)) powershell -NoProfile -ExecutionPolicy Bypass -File pruebas/oculto.ps1 -Orden "node pruebas/$p.js $E/respawn-prueba.exe $1/salida-$p" -Registro "$1/$p.log" -Segundos 95 > /dev/null &
  [ $((n%40)) = 0 ] && wait
done
wait
for p in ${PARTES:-app comodo paridad llamadas mudo actualizar registro}; do echo "== $p"; grep -v '^  ok ' "$1/$p.log"; done
