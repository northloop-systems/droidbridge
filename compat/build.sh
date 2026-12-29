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

# rust NAME SOURCE [OPTION ...]: an object file
rust() {
    local name=$1 source=$2
    shift 2
    offline "$rustc" --edition=2021 --target=aarch64-linux-android --crate-type lib --emit=obj -D warnings \
        -C panic=abort -C relocation-model=pic -C opt-level=2 --crate-name "$name" "$@" "$repo/$source" -o "$work/$name.o"
}
# c NAME SOURCE [OPTION ...]: an object file
c() {
    local name=$1 source=$2
    shift 2
    offline clang --target=aarch64-linux-android -ffreestanding -fPIC -c "$@" "$repo/$source" -o "$work/$name.o"
}
library() {
    local name=$1 list=()
    shift
    if [[ -f $here/exports/$name.map ]]; then list=(--no-undefined-version --version-script "$here/exports/$name.map"); fi
    link_library "$out/$name.so" "${list[@]}" "$@"
}

rust ddb_installed_log runtime/bridge/src/installed_liblog.rs
c log_format runtime/bridge/src/log_format.c -O2 -Wall -Werror
library liblog "$work/ddb_installed_log.o" "$work/log_format.o"

rust ddb_native_window compat/native-window/src/lib.rs
rust ddb_configuration compat/configuration/src/lib.rs
rust ddb_installed_surface runtime/bridge/src/installed_surface.rs
rust ddb_installed_looper compat/looper/src/lib.rs
rust ddb_installed_sensors runtime/bridge/src/sensors.rs
offline "$rustc" --edition=2021 --target=aarch64-linux-android --crate-type staticlib \
    --cfg installed_asset_lib -D warnings -C panic=abort -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_installed_assets "$here/assets-abi/src/lib.rs" -o "$work/assets.a"
library libandroid -rpath '$ORIGIN' "$work"/{ddb_native_window,ddb_configuration,ddb_installed_surface,ddb_installed_looper,ddb_installed_sensors}.o \
    --whole-archive "$work/assets.a" --no-whole-archive

c live_egl runtime/graphics/live-egl.c
library libEGL "$work/live_egl.o" "$out/libandroid.so" "$bionic/lib64/bionic/libdl.so"
c capture runtime/graphics/capture.c -O2
library libGLESv2 "$work/capture.o"
# As in Android, both versions of OpenGL ES are the same library.
library libGLESv3 -rpath '$ORIGIN' "$out/libGLESv2.so"

offline "$rustc" --edition=2021 --target=aarch64-linux-android --crate-type rlib -D warnings -C panic=abort \
    -C relocation-model=pic -C opt-level=2 --crate-name ddb_system "$repo/runtime/system/src/lib.rs" -o "$work/libddb_system.rlib"
offline "$rustc" --edition=2021 --target=aarch64-linux-android --crate-type staticlib -D warnings -C panic=abort \
    -C relocation-model=pic -C opt-level=2 --crate-name ddb_opensles --extern "ddb_system=$work/libddb_system.rlib" \
    "$here/opensles/src/lib.rs" -o "$work/opensles.a"
library libOpenSLES --whole-archive "$work/opensles.a" --no-whole-archive "$bionic/lib64/bionic/libdl.so"
rust ddb_media_format compat/media-format/src/lib.rs
library libmediandk -rpath '$ORIGIN' "$work/ddb_media_format.o"

RUSTC=$rustc offline "$(dirname -- "$rustc")/cargo" build --offline --locked --release \
    --manifest-path "$here/android-zlib/Cargo.toml" --target-dir "$work/zlib" --target aarch64-linux-android
library libz --gc-sections --strip-all --whole-archive "$work/zlib/aarch64-linux-android/release/libddb_android_zlib.a" --no-whole-archive
# See that it works on Android's own libraries.
c check compat/android-zlib/check.c -O2 -Wall -Werror
mkdir "$work/check"
cp -- "$out/libz.so" "$work/check/"
link_program "$work/check/check" "$work/check.o" "$work/check/libz.so"
run_program "$qemu" "$work/check" check
