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

check_sha256() {
    local actual
    actual=$(sha256sum -- "$1")
    if [[ ${actual%% *} != "$2" ]]; then
        printf 'Unexpected SHA-256 for %s\n' "$1" >&2
        exit 1
    fi
}

# Pin both compilers and the guest/emulator binaries to the verified proof environment.
check_sha256 "$llvm" 3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
check_sha256 "$qemu" 73cc2584f119f9e74c85c0a8549dbb6fd104ae3897a06a7500797f9e5b4d0943
check_sha256 "$cross/lib/libc.so.6" ce67859ef338d8558a7fd7cff9a1effe5677ff9f7eea90641a2c051c51fab7ac
check_sha256 "$cross/lib/ld-linux-aarch64.so.1" 393ca646b316f6cb31dc82dc72becff344bf6491458f98c07036fea73f1db55e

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

sandboxed_qemu() {
    # unshare first supplies an empty network namespace, independently of
    # bubblewrap's mount isolation. No host HOME, display, GPU or socket is bound.
    unshare -Urn -- timeout --kill-after=2s 15s prlimit --as=805306368 --cpu=10 --nofile=128 -- \
        bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
        --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
        --ro-bind "$qemu" /qemu-aarch64 \
        --ro-bind "$cross/lib/libc.so.6" /sysroot/lib/libc.so.6 \
        --ro-bind "$cross/lib/ld-linux-aarch64.so.1" /sysroot/lib/ld-linux-aarch64.so.1 \
        --ro-bind "$1" /fixture --proc /proc --dev /dev --size 16777216 --tmpfs /tmp \
        --chdir /fixture /qemu-aarch64 -L /sysroot -s 1048576 /fixture/linux_guest_probe
}

for attempt in 1 2 3; do
    output=$(sandboxed_qemu "$fixture/with")
    test "$output" = DDB_AARCH64_JNI_ABI_DT_NEEDED_RESULT=42
    printf 'Run %s: %s\n' "$attempt" "$output"
done
rc=0
output=$(sandboxed_qemu "$fixture/without") || rc=$?
test "$rc" -eq 3
printf '%s\n' "$output" | grep -F libddb_companion.so
printf 'Missing dependency control correctly exited %s\n' "$rc"
