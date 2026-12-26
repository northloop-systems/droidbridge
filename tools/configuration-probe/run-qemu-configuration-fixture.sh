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

# shellcheck source=../translation-probe/fixture-support.sh
source "$proof_tools/fixture-support.sh"
verify_qemu_probe_inputs
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955

scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
fixture="$scratch/fixture"
mkdir -- "$fixture"

common=(--target=aarch64-linux-android --edition=2021 --crate-type=lib --emit=obj
    -C panic=abort -C relocation-model=pic -C opt-level=2 -D warnings)
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_configuration "$repo/compat/configuration/src/lib.rs" \
    -o "$scratch/configuration.o"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_configuration_driver "$source_dir/src/driver.rs" \
    -o "$scratch/driver.o"
unshare -Urn -- python3 "$proof_tools/compile_arm64_objects.py" "$llvm" "$scratch" \
    "$source_dir/src/linux_configuration_harness.ll"
(
    cd -- "$fixture"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --version-script="$source_dir/src/exports.map" --soname libandroid.so -o libandroid.so "$scratch/configuration.o"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined --dynamic-linker /lib/ld-linux-aarch64.so.1 \
        -e _start -z noexecstack -rpath '$ORIGIN' -o linux_guest_probe \
        "$scratch/linux_configuration_harness.o" "$scratch/driver.o" libandroid.so "$cross/lib/libc.so.6"
    for file in linux_guest_probe libandroid.so; do
        readelf -h "$file" | grep -E 'Machine:.*AArch64' >/dev/null
    done
    readelf -d linux_guest_probe | grep -F 'Shared library: [libandroid.so]' >/dev/null
    readelf -d libandroid.so | grep -F 'Library soname: [libandroid.so]' >/dev/null
    if readelf -d libandroid.so | grep '(NEEDED)'; then
        echo 'configuration fixture must not depend on any other library' >&2
        exit 1
    fi
    manifest=$(readelf -W --dyn-syms libandroid.so | awk '$5 == "GLOBAL" && $7 != "UND" { print $8 }' | sort)
    expected_exports=$'AConfiguration_copy\nAConfiguration_delete\nAConfiguration_diff\nAConfiguration_getDensity\nAConfiguration_getOrientation\nAConfiguration_getSdkVersion\nAConfiguration_new\nAConfiguration_setDensity\nAConfiguration_setOrientation\nAConfiguration_setSdkVersion'
    test "$manifest" = "$expected_exports"
)

for repeat in 1 2 3; do
    result=$(sandboxed_qemu "$fixture" linux_guest_probe 2>&1)
    test "$result" = 'DDB_ARM64_CONFIGURATION_CONTRACT=PASS'
    printf 'Run %s: %s\n' "$repeat" "$result"
done
# Control: the binary cannot pass or start against anything other than the
# fixture's mounted libandroid.so, because no system liblog is present in the sandbox.
mkdir -- "$scratch/without-liblog"
cp -- "$fixture/linux_guest_probe" "$scratch/without-liblog/"
if failure=$(sandboxed_qemu "$scratch/without-liblog" linux_guest_probe 2>&1); then
    echo 'Probe unexpectedly ran without libandroid.so' >&2
    exit 1
else
    test "$?" -eq 127
    [[ $failure == *'libandroid.so: cannot open shared object file: No such file or directory'* ]]
fi
printf 'Missing libandroid.so control: PASS\n'
