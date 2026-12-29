#!/bin/bash
# bash pruebas/nube.sh EXE|web SALIDA PRUEBA...: las pasa de dos en dos y falla si alguna falla (GitHub Actions)
EXE=$1; S=$2; shift 2; cd "$(dirname "$0")/.."; mkdir -p "$S"; n=0; r=0
for p in "$@"; do
  n=$((n + 20))
  if [ "$EXE" = web ]; then PUERTO=$((55200 + n)) timeout 200 node "pruebas/$p.js" web "$S/$p" > "$S/$p.log" 2>&1 &
  else PUERTO=$((54980 + n)) powershell -NoProfile -ExecutionPolicy Bypass -File pruebas/oculto.ps1 -Orden "node pruebas/$p.js $EXE $S/$p" -Registro "$S/$p.log" -Segundos 200 & fi
  [ $((n % 40)) = 0 ] && wait
done
wait
for p in "$@"; do
  echo "== $p"; grep -v '^  ok ' "$S/$p.log" | cut -c1-900 | head -60
  grep -qE '^TOTAL [1-9][0-9]* ok, 0 mal' "$S/$p.log" || r=1
done
exit $r
