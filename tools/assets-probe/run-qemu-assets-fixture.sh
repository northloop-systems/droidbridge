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
unshare -Urn -- "$rustc" "${common[@]}" --crate-name=ddb_assets --crate-type=rlib \
    "$repo/compat/assets/src/lib.rs" --out-dir "$fixture"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name=ddb_asset_abi --crate-type=lib --emit=obj     --extern "ddb_assets=$fixture/libddb_assets.rlib" "$source_dir/src/abi.rs" -o "$fixture/abi.o"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name=ddb_asset_driver --crate-type=staticlib     --extern "ddb_assets=$fixture/libddb_assets.rlib" "$source_dir/src/driver.rs" -o "$fixture/libddb_asset_driver.a"
unshare -Urn -- python3 "$proof_tools/compile_arm64_objects.py" "$llvm" "$fixture" \
    "$source_dir/src/asset_harness.ll"
(
    cd "$fixture"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined \
        --dynamic-linker /lib/ld-linux-aarch64.so.1 -e _start -z noexecstack \
        -o linux_guest_probe asset_harness.o abi.o libddb_asset_driver.a "$cross/lib/libc.so.6"
    readelf -h linux_guest_probe | grep 'Machine:.*AArch64' >/dev/null
    readelf -s --wide linux_guest_probe | grep -E 'AAsset_read$' >/dev/null
)
for repeat in 1 2 3; do
    result=$(sandboxed_qemu "$fixture" linux_guest_probe)
    test "$result" = 'DDB_ASSET_READ_SEEK_EOF_ABI=PASS'
    printf 'Run %s: %s\n' "$repeat" "$result"
done
