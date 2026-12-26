#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C

if [[ $# != 4 ]]; then
    echo "Usage: $0 QEMU_AARCH64 ARM64_SYSROOT LIBLLVM_19 RUST_LLD" >&2
    exit 1
fi
qemu=$(realpath "$1")
cross=$(realpath "$2")
llvm=$(realpath "$3")
lld=$(realpath "$4")
source_dir=$(cd -- "$(dirname -- "$0")" && pwd)
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
mkdir -p "$fixture/with" "$fixture/without"

# shellcheck source=fixture-support.sh
source "$source_dir/fixture-support.sh"
verify_qemu_probe_inputs

# No Android SDK, app package, guest code execution or extra dependency acquisition in build.
unshare -Urn -- python3 "$source_dir/compile_arm64_objects.py" "$llvm" "$fixture/with"
(
    cd "$fixture/with"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --soname libddb_companion.so -o libddb_companion.so companion.o
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --soname libddb_probe.so -rpath '$ORIGIN' -o libddb_probe.so probe.o libddb_companion.so
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined \
        --dynamic-linker /lib/ld-linux-aarch64.so.1 -e _start -z noexecstack \
        -o linux_guest_probe linux_guest_harness.o "$cross/lib/libc.so.6"
    for file in linux_guest_probe libddb_probe.so libddb_companion.so; do
        readelf -h "$file" | grep -E 'Machine:.*AArch64' >/dev/null
    done
    readelf -d libddb_probe.so | grep -F 'Shared library: [libddb_companion.so]' >/dev/null
    readelf --dyn-syms --wide libddb_probe.so | \
        grep -F Java_org_northloop_ddb_ProbeActivity_nativeProbe >/dev/null
    cp linux_guest_probe libddb_probe.so "$fixture/without/"
)


for attempt in 1 2 3; do
    output=$(sandboxed_qemu "$fixture/with" linux_guest_probe)
    test "$output" = DDB_AARCH64_JNI_ABI_DT_NEEDED_RESULT=42
    printf 'Run %s: %s\n' "$attempt" "$output"
done
rc=0
output=$(sandboxed_qemu "$fixture/without" linux_guest_probe) || rc=$?
test "$rc" -eq 3
printf '%s\n' "$output" | grep -F libddb_companion.so
printf 'Missing dependency control correctly exited %s\n' "$rc"
