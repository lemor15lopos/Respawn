#!/bin/bash
# Crea programa/Respawn.apk. La firma se guarda en movil/firma: sin ella no se puede actualizar la app instalada.
set -e
cd "$(dirname "$0")"; AQUI=$(cygpath -m "$PWD"); LAD=$(cygpath -m "$LOCALAPPDATA")
[ -n "$GITHUB_ACTIONS" ] && export ANDROID_HOME="$(cygpath -m "$ANDROID_HOME")" || export ANDROID_HOME="$LAD/Android/Sdk"
N=$(ls -d "$ANDROID_HOME"/ndk/* | tail -1)/toolchains/llvm/prebuilt/windows-x86_64/bin
H=$(ls -d "$ANDROID_HOME"/build-tools/3[5-9]* | tail -1); PLAT="$ANDROID_HOME/platforms/android-36/android.jar"
export JAVA_HOME=$(cygpath -m "$(dirname "$(dirname "$(which keytool)")")") ANDROID_PLATFORM=android-36 ANDROID_NDK_HOME="${N%/toolchains*}" ANDROID_NDK="${N%/toolchains*}"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$N/aarch64-linux-android29-clang.cmd" CC_aarch64_linux_android="$N/aarch64-linux-android29-clang.cmd" CXX_aarch64_linux_android="$N/aarch64-linux-android29-clang++.cmd" AR_aarch64_linux_android="$N/llvm-ar.exe"
S=salida
# HECHO=<apk sin firmar de GitHub>: solo lo firma
if [ -n "$HECHO" ]; then mkdir -p $S ../../programa; cp "$HECHO" $S/alineado.apk; else
bash ../compilar.sh build --release --target aarch64-linux-android -p respawn_movil -j "${HILOS:-8}"
rm -rf $S; mkdir -p ../../programa $S/clases $S/gen $S/apk/lib/arm64-v8a
cp "$LAD/respawn-target/aarch64-linux-android/release/librespawn_movil.so" $S/apk/lib/arm64-v8a/
"$H/aapt2" compile --dir android/res -o $S/res.zip
"$H/aapt2" link -o $S/base.apk -I "$PLAT" --manifest android/AndroidManifest.xml --java $S/gen --min-sdk-version 29 --target-sdk-version 34 --version-code "${CODIGO:-1}" --version-name 5.0.4 $S/res.zip
"$JAVA_HOME/bin/javac" -nowarn -encoding UTF-8 --release 11 -classpath "$PLAT" -d $S/clases $(find android/java $S/gen -name '*.java')
"$H/d8.bat" --release --min-api 29 --lib "$PLAT" --output $S/apk $(find $S/clases -name '*.class')
cp $S/base.apk $S/junto.apk
(cd $S/apk && "$JAVA_HOME/bin/jar" -uf0M ../junto.apk classes.dex lib)
"$H/zipalign" -f -P 16 4 $S/junto.apk $S/alineado.apk
fi
[ -n "$GITHUB_ACTIONS" ] && { ls -la $S/alineado.apk; exit; }
if [ ! -f firma/respawn.jks ]; then
  mkdir -p firma; C=$(node -e 'console.log(require("crypto").randomBytes(18).toString("hex"))'); printf %s "$C" > firma/clave.txt
  "$JAVA_HOME/bin/keytool" -genkeypair -keystore firma/respawn.jks -alias respawn -keyalg RSA -keysize 3072 -validity 20000 -storepass "$C" -dname "CN=Respawn" 2>/dev/null
fi
"$H/apksigner.bat" sign --ks firma/respawn.jks --ks-pass file:firma/clave.txt --out ../../programa/Respawn.apk $S/alineado.apk
rm -f ../../programa/Respawn.apk.idsig
"$H/apksigner.bat" verify --print-certs ../../programa/Respawn.apk | head -2; "$H/zipalign" -c -P 16 4 ../../programa/Respawn.apk && echo "APK listo: $(stat -c %s ../../programa/Respawn.apk) bytes"
