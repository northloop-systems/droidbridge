#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C

if [[ $# != 5 ]]; then
    echo "Usage: $0 QEMU_AARCH64 ARM64_SYSROOT LIBLLVM_19 RUST_LLD RUSTC" >&2
    exit 1
fi
qemu=$(realpath "$1")
cross=$(realpath "$2")
llvm=$(realpath "$3")
lld=$(realpath "$4")
rustc=$(realpath "$5")
source_dir=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$source_dir/../.." && pwd)
proof_tools="$repo/tools/translation-probe"
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT

# shellcheck source=../translation-probe/fixture-support.sh
source "$proof_tools/fixture-support.sh"
verify_qemu_probe_inputs
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955

common=(--target=aarch64-linux-android --edition=2021 -C panic=abort -C relocation-model=pic -C opt-level=2 -D warnings)
unshare -Urn -- "$rustc" "${common[@]}" --crate-name=ddb_jni --crate-type=rlib \
    "$source_dir/src/jni.rs" --out-dir "$fixture"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name=ddb_guest --crate-type=lib --emit=obj \
    --extern "ddb_jni=$fixture/libddb_jni.rlib" "$source_dir/src/guest.rs" -o "$fixture/guest.o"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name=ddb_driver --crate-type=lib --emit=obj \
    --extern "ddb_jni=$fixture/libddb_jni.rlib" "$source_dir/src/driver.rs" -o "$fixture/driver.o"
unshare -Urn -- python3 "$proof_tools/compile_arm64_objects.py" "$llvm" "$fixture" \
    "$proof_tools/src/companion.ll" "$source_dir/src/linux_jni_harness.ll"
(
    cd "$fixture"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --soname libddb_companion.so -o libddb_companion.so companion.o
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --soname libddb_jni_guest.so -rpath '$ORIGIN' -o libddb_jni_guest.so guest.o libddb_companion.so
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined \
        --dynamic-linker /lib/ld-linux-aarch64.so.1 -e _start -z noexecstack \
        -o linux_jni_harness linux_jni_harness.o driver.o "$cross/lib/libc.so.6"
    for file in linux_jni_harness libddb_jni_guest.so libddb_companion.so; do
        readelf -h "$file" | grep -E 'Machine:.*AArch64' >/dev/null
    done
    readelf -d libddb_jni_guest.so | grep -F 'Shared library: [libddb_companion.so]' >/dev/null
)
for repeat in 1 2 3; do
    result=$(sandboxed_qemu "$fixture" linux_jni_harness)
    test "$result" = 'DDB_NONNULL_JNI_GETVERSION_CALLBACK=1 RESULT=42 NEGATIVE_CONTROLS=3'
    printf 'Run %s: %s\n' "$repeat" "$result"
done
