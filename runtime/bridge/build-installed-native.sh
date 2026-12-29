#!/usr/bin/env bash
set -euo pipefail
umask 077
[[ $# == 6 ]] || { echo "Usage: $0 ARM64_SYSROOT LIBLLVM_19 LLD RUSTC NEW_OUT_DIR BIONIC_ROOT" >&2; exit 1; }
cross=$(realpath "$1")
llvm=$(realpath "$2")
lld=$(realpath "$3")
rustc=$(realpath "$4")
out=$(realpath -m "$5")
bionic=$(realpath "$6")
source_dir=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$source_dir/../.." && pwd)
source "$repo/tools/translation-probe/fixture-support.sh"
source "$repo/tools/bionic-probe/runtime-support.sh"
verify_bionic_fixture "$bionic"
check_sha256 "$llvm" 3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955
check_sha256 "$cross/lib/libc.so.6" ce67859ef338d8558a7fd7cff9a1effe5677ff9f7eea90641a2c051c51fab7ac
mkdir -m 700 "$out"
host=(--edition=2021 -D warnings -C panic=abort)
guest=("${host[@]}" --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2)
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_fixture_jni --crate-type rlib "$source_dir/src/abi.rs" -o "$out/libddb_host_jni.rlib"
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_live_jni --crate-type cdylib \
    --extern "ddb_fixture_jni=$out/libddb_host_jni.rlib" "$source_dir/src/host.rs" -o "$out/libddb_live_jni.so"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_fixture_jni --crate-type rlib "$source_dir/src/abi.rs" -o "$out/libddb_guest_jni.rlib"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_system --crate-type rlib "$repo/runtime/system/src/lib.rs" -o "$out/libddb_system.rlib"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_guest --crate-type staticlib --extern "ddb_system=$out/libddb_system.rlib" \
    --extern "ddb_fixture_jni=$out/libddb_guest_jni.rlib" "$source_dir/src/guest.rs" -o "$out/libddb_guest.a"
link_bionic_fixture "$bionic" "$out/bionic_jni_harness" "$out/libddb_guest.a"
readelf -W -l "$out/bionic_jni_harness" | grep -F /system/bin/linker64 >/dev/null
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_runtime_session --crate-type rlib \
    "$repo/src/runtime_session.rs" -o "$out/libddb_runtime_session.rlib"
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_opensles --crate-type rlib \
    --cfg 'feature="host"' "$repo/compat/opensles/src/lib.rs" -o "$out/libddb_opensles.rlib"
unshare -Urn -- "$rustc" "${host[@]}" --extern "ddb_runtime_session=$out/libddb_runtime_session.rlib" \
    --extern "ddb_opensles=$out/libddb_opensles.rlib" --extern "ddb_fixture_jni=$out/libddb_host_jni.rlib" "$source_dir/src/supervisor.rs" -o "$out/supervisor"
readelf -h "$out/libddb_live_jni.so" | grep 'Machine:.*X86-64' >/dev/null
readelf -h "$out/bionic_jni_harness" | grep 'Machine:.*AArch64' >/dev/null
echo 'DDB installed scalar native runtime built; no app module created'
