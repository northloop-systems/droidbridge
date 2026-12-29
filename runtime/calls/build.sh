#!/usr/bin/env bash
# Builds what connects an app's Java side with its ARM64 side: the JNI library for
# this computer, and the program that hosts the app's libraries.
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
    offline "$rustc" --edition=2021 -D warnings -C panic=abort -C opt-level=2 --crate-name "$name" --crate-type "$type" \
        "$@" "$repo/$source" -o "$out/$to"
}
rust ddb_calls cdylib runtime/calls/src/host.rs libddb_calls.so

android=(--target=aarch64-linux-android -C relocation-model=pic)
rust ddb_system rlib runtime/system/src/lib.rs libddb_system.rlib "${android[@]}"
rust ddb_calls_guest staticlib runtime/calls/src/guest.rs libddb_calls_guest.a "${android[@]}" --extern "ddb_system=$out/libddb_system.rlib"
link_program "$out/calls_guest" "$out/libddb_calls_guest.a"
