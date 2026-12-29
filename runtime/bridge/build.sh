#!/usr/bin/env bash
# Builds what connects an app's Java side with its ARM64 side: the supervisor and
# the JNI library for this computer, and the program that hosts the app's libraries.
set -euo pipefail
umask 077
[[ $# == 4 ]] || { echo "Usage: $0 RUSTC LLD BIONIC NEW_FOLDER" >&2; exit 1; }
here=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$here/../.." && pwd)
source "$repo/tools/bionic/support.sh"
use_rust "$1" "$2"
use_bionic "$3"
mkdir -- "$4"
out=$(realpath -- "$4")

# rust NAME TYPE SOURCE OUTPUT [OPTION ...]
rust() {
    local name=$1 type=$2 source=$3 to=$4
    shift 4
    offline "$rustc" --edition=2021 -D warnings -C panic=abort --crate-name "$name" --crate-type "$type" \
        "$@" "$repo/$source" -o "$out/$to"
}
rust ddb_fixture_jni rlib runtime/bridge/src/abi.rs libddb_host_jni.rlib
rust ddb_live_jni cdylib runtime/bridge/src/host.rs libddb_live_jni.so --extern "ddb_fixture_jni=$out/libddb_host_jni.rlib"
rust ddb_opensles rlib compat/opensles/src/lib.rs libddb_opensles.rlib --cfg 'feature="host"'
rust supervisor bin runtime/bridge/src/supervisor.rs supervisor \
    --extern "ddb_opensles=$out/libddb_opensles.rlib" --extern "ddb_fixture_jni=$out/libddb_host_jni.rlib"

android=(--target=aarch64-linux-android -C relocation-model=pic -C opt-level=2)
rust ddb_fixture_jni rlib runtime/bridge/src/abi.rs libddb_guest_jni.rlib "${android[@]}"
rust ddb_system rlib runtime/system/src/lib.rs libddb_system.rlib "${android[@]}"
rust ddb_guest staticlib runtime/bridge/src/guest.rs libddb_guest.a "${android[@]}" \
    --extern "ddb_system=$out/libddb_system.rlib" --extern "ddb_fixture_jni=$out/libddb_guest_jni.rlib"
link_program "$out/bionic_jni_harness" "$out/libddb_guest.a"
