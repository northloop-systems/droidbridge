#!/usr/bin/env bash
set -euo pipefail
umask 077
if [[ $# != 4 ]]; then exit 1; fi
rustc=$(realpath -- "$1")
lld=$(realpath -- "$2")
bionic=$(realpath -- "$3")
out=$(realpath -- "$4")
tools=$(cd -- "$(dirname -- "$0")/../../tools" && pwd)
repo=$(cd -- "$tools/.." && pwd)
source "$tools/translation-probe/fixture-support.sh"
source "$tools/bionic-probe/runtime-support.sh"
verify_bionic_fixture "$bionic"
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
common=(--target=aarch64-linux-android --edition=2021 -C panic=abort -C relocation-model=pic -C opt-level=2 -D warnings)
{ printf '#![no_std]\n'; cat "$repo/compat/opensles/src/abi.rs"; } > "$out/opensles_abi.rs"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_sl_abi --crate-type rlib \
    "$out/opensles_abi.rs" -o "$out/libddb_sl_abi.rlib"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_opensles --crate-type lib --emit=obj \
    "$repo/compat/opensles/src/lib.rs" -o "$out/opensles.o"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_audio_guest --crate-type lib --emit=obj \
    --cfg authored_session --extern "ddb_sl_abi=$out/libddb_sl_abi.rlib" \
    "$tools/opensles-probe/src/guest.rs" -o "$out/audio_guest.o"
unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
    --soname libOpenSLES.so --version-script "$tools/opensles-probe/src/exports.map" \
    -o "$out/libOpenSLES.so" "$out/opensles.o" "$bionic/lib64/bionic/libc.so"
