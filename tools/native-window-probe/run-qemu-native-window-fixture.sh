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
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_native_window "$repo/compat/native-window/src/lib.rs" \
    -o "$scratch/native_window.o"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_native_window_driver "$source_dir/src/driver.rs" \
    -o "$scratch/driver.o"
unshare -Urn -- python3 "$proof_tools/compile_arm64_objects.py" "$llvm" "$scratch" \
    "$source_dir/src/linux_native_window_harness.ll"
(
    cd -- "$fixture"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --version-script="$source_dir/src/exports.map" --soname libandroid.so -o libandroid.so "$scratch/native_window.o"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined --dynamic-linker /lib/ld-linux-aarch64.so.1 \
        -e _start -z noexecstack -rpath '$ORIGIN' -o linux_guest_probe \
        "$scratch/linux_native_window_harness.o" "$scratch/driver.o" libandroid.so "$cross/lib/libc.so.6"
    for file in linux_guest_probe libandroid.so; do
        readelf -h "$file" | grep -E 'Machine:.*AArch64' >/dev/null
    done
    readelf -d linux_guest_probe | grep -F 'Shared library: [libandroid.so]' >/dev/null
    readelf -d libandroid.so | grep -F 'Library soname: [libandroid.so]' >/dev/null
    if readelf -d libandroid.so | grep '(NEEDED)'; then
        echo 'native-window fixture must not depend on any other library' >&2
        exit 1
    fi
    manifest=$(readelf -W --dyn-syms libandroid.so | awk '$5 == "GLOBAL" && $7 != "UND" { print $8 }' | sort)
    expected_exports=$'ANativeWindow_acquire\nANativeWindow_getFormat\nANativeWindow_getHeight\nANativeWindow_getWidth\nANativeWindow_lock\nANativeWindow_release\nANativeWindow_setBuffersGeometry\nANativeWindow_unlockAndPost\nddb_window_copy_posted\nddb_window_create\nddb_window_posted_sequence'
    test "$manifest" = "$expected_exports"
)

for repeat in 1 2 3; do
    sandboxed_qemu "$fixture" linux_guest_probe > "$scratch/rgba" 2> "$scratch/stderr"
    test ! -s "$scratch/stderr"
    python3 - "$scratch/rgba" "$repeat" <<'CHECK'
import hashlib
import sys
from pathlib import Path

actual = Path(sys.argv[1]).read_bytes()
expected = bytes(channel for y in range(3) for x in range(5)
                 for channel in (17*x + 3, 31*y + 5, x+y+7, 255))
if actual != expected:
    raise SystemExit("Posted RGBA frame did not match reference pixels")
print(f"Run {sys.argv[2]}: 5x3 RGBA payload exact, SHA-256 {hashlib.sha256(actual).hexdigest()}")
CHECK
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
