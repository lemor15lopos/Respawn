#!/bin/bash
# OpenH264 es C++: su biblioteca va dentro del .exe para no depender de ninguna DLL. Las rutas personales no se guardan en el programa.
LL=$(ls -d "$(cygpath -u "$LOCALAPPDATA")"/llvm-mingw/*ucrt-x86_64 | tail -1)
export PATH="$HOME/.cargo/bin:$LL/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$(cygpath -m "$LOCALAPPDATA")/respawn-target}" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-8}"
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnullvm
SIN="--remap-path-prefix=$USERPROFILE=~ --remap-path-prefix=$(cygpath -m "$USERPROFILE")=~"
export CXXSTDLIB_x86_64_pc_windows_gnullvm="static=c++" CXXSTDLIB_aarch64_linux_android="c++_static"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-L native=$(cygpath -m "$LL")/x86_64-w64-mingw32/lib $SIN"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-lc++abi $SIN"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-C link-arg=-zstack-size=4194304 $SIN"
cd "$(dirname "$0")" || exit 1
[ -n "$GITHUB_ACTIONS" ] && exec cargo "$@"
exec python suave.py cargo "$@"
