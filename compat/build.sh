#!/usr/bin/env bash
# Builds Android's native libraries, as far as they are implemented, for the app.
# Each file in exports lists what a library offers.
set -euo pipefail
umask 077
[[ $# == 5 ]] || { echo "Usage: $0 RUSTC LLD QEMU BIONIC NEW_FOLDER" >&2; exit 1; }
here=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$here/.." && pwd)
source "$repo/tools/bionic/support.sh"
use_rust "$1" "$2"
qemu=$(realpath -- "$3")
check_sha256 "$qemu" 73cc2584f119f9e74c85c0a8549dbb6fd104ae3897a06a7500797f9e5b4d0943
use_bionic "$4"
mkdir -- "$5"
out=$(realpath -- "$5")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

# rust NAME SOURCE [OPTION ...]
rust() {
    local name=$1 source=$2
    shift 2
    offline "$rustc" --edition=2021 --target=aarch64-linux-android -D warnings -C panic=abort \
        -C relocation-model=pic -C opt-level=2 --crate-name "$name" "$@" "$repo/$source"
}
# c NAME SOURCE [OPTION ...]: an object file
c() {
    local name=$1 source=$2
    shift 2
    offline clang --target=aarch64-linux-android -ffreestanding -fPIC -c "$@" "$repo/$source" -o "$work/$name.o"
}
# library NAME [INPUT ...]
library() {
    local name=$1
    shift
    link_library "$out/$name.so" --no-undefined-version --version-script "$here/exports/$name.map" "$@"
}
# safe_library NAME CRATE [INPUT ...]: one that is written in Rust, on top of runtime/system
safe_library() {
    local name=$1 crate=$2
    shift 2
    rust "ddb_$crate" "compat/$crate/src/lib.rs" --crate-type staticlib --extern "ddb_system=$work/libddb_system.rlib" -o "$work/$crate.a"
    library "$name" --gc-sections --strip-all --whole-archive "$work/$crate.a" --no-whole-archive "$@" "$bionic/lib64/bionic/libdl.so"
}

rust ddb_system runtime/system/src/lib.rs --crate-type rlib -o "$work/libddb_system.rlib"
safe_library libandroid android
c format compat/log/src/format.c -O2 -Wall -Werror
safe_library liblog log "$work/format.o"
safe_library libmediandk media
safe_library libOpenSLES opensles
safe_library libaaudio aaudio

# These belong to the drawing in runtime/graphics. They offer all that they have.
c live_egl runtime/graphics/live-egl.c
link_library "$out/libEGL.so" "$work/live_egl.o" "$out/libandroid.so" "$bionic/lib64/bionic/libdl.so"
c capture runtime/graphics/capture.c -O2
link_library "$out/libGLESv2.so" "$work/capture.o"
# As in Android, both versions of OpenGL ES are the same library.
link_library "$out/libGLESv3.so" -rpath '$ORIGIN' "$out/libGLESv2.so"
c gles1 runtime/graphics/gles1.c -O2 -Wall -Werror
link_library "$out/libGLESv1_CM.so" -rpath '$ORIGIN' "$work/gles1.o" "$out/libGLESv2.so"

RUSTC=$rustc offline "$(dirname -- "$rustc")/cargo" build --offline --locked --release \
    --manifest-path "$here/android-zlib/Cargo.toml" --target-dir "$work/zlib" --target aarch64-linux-android
library libz --gc-sections --strip-all --whole-archive "$work/zlib/aarch64-linux-android/release/libddb_android_zlib.a" --no-whole-archive
c stdcpp compat/stdcpp/stdcpp.c -O2 -Wall -Werror
library libstdc++ "$work/stdcpp.o"
# See that these work on Android's own libraries.
c check compat/android-zlib/check.c -O2 -Wall -Werror
mkdir "$work/check"
cp -- "$out/libz.so" "$work/check/"
link_program "$work/check/check" "$work/check.o" "$work/check/libz.so"
run_program "$qemu" "$work/check" check
c check-stdcpp compat/stdcpp/check.c -O2 -Wall -Werror
cp -- "$out/libstdc++.so" "$work/check/"
link_program "$work/check/check-stdcpp" "$work/check-stdcpp.o" "$work/check/libstdc++.so"
run_program "$qemu" "$work/check" check-stdcpp
