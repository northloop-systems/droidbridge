#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C

if [[ $# -lt 5 || $# -gt 10 ]]; then
    echo "Usage: $0 QEMU_AARCH64 ARM64_SYSROOT LIBLLVM_19 RUST_LLD RUSTC [--self-test] [--bionic BIONIC_FIXTURE_ROOT] [--size 40x30]" >&2
    exit 1
fi
qemu=$(realpath "$1")
cross=$(realpath "$2")
llvm=$(realpath "$3")
lld=$(realpath "$4")
rustc=$(realpath "$5")
shift 5
self_test=false
size=32x24
bytes=3072
sized_args=()
bionic=
while [[ $# -gt 0 ]]; do
    case "$1" in
        --self-test) [[ $self_test == false ]]; self_test=true; shift ;;
        --bionic)
            [[ -z $bionic && $# -ge 2 ]]
            bionic=$(realpath -- "$2")
            shift 2
            ;;
        --size)
            [[ $size == 32x24 && $# -ge 2 && $2 == 40x30 ]]
            size=$2
            bytes=4800
            sized_args=(--cfg authored_sized)
            shift 2
            ;;
        *) echo 'Invalid native-services fixture option.' >&2; exit 1 ;;
    esac
done
source_dir=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$source_dir/../.." && pwd)
proof_tools="$repo/tools/translation-probe"

# shellcheck source=../translation-probe/fixture-support.sh
source "$proof_tools/fixture-support.sh"
verify_qemu_probe_inputs
harness=linux_guest_probe
if [[ -n $bionic ]]; then
    source "$repo/tools/bionic-probe/runtime-support.sh"
    verify_bionic_fixture "$bionic"
    harness=bionic_services_harness
fi
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955

scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
fixture="$scratch/fixture"
mkdir -- "$fixture"

if [[ $self_test == true ]]; then
    [[ $size == 32x24 ]]
    # Independent authored reference, identical to the managed-raster fixture.
    python3 - "$scratch/input.rgba" <<'PY'
import sys
from pathlib import Path
frame = bytes(c for y in range(24) for x in range(32)
              for c in ((0xd0, 0x40, 0x20, 255) if 6 <= x < 20 and 5 <= y < 17
                        else (0x11, 0x22, 0x33, 255)))
Path(sys.argv[1]).write_bytes(frame)
PY
else
    # Never buffer arbitrary input. Read at most one byte beyond our exact
    # bound and fail if short, long or if the supplied pipe never finishes.
    timeout --kill-after=1s 5s head -c "$((bytes + 1))" > "$scratch/input.rgba"
fi
if [[ $(wc -c < "$scratch/input.rgba") -ne $bytes ]]; then
    printf 'Expected exactly %s bytes of authored %s RGBA frame input\n' "$bytes" "$size" >&2
    exit 1
fi

common=(--target=aarch64-linux-android --edition=2021 --crate-type=lib --emit=obj
    -C panic=abort -C relocation-model=pic -C opt-level=2 -D warnings)
for component in liblog configuration native-window; do
    unshare -Urn -- "$rustc" "${common[@]}" --crate-name "ddb_${component//-/_}" \
        "$repo/compat/$component/src/lib.rs" -o "$scratch/$component.o"
done
unshare -Urn -- "$rustc" "${common[@]}" "${sized_args[@]}" --crate-name ddb_services_guest "$source_dir/src/guest.rs" \
    -o "$scratch/guest.o"
service_ir="$source_dir/src/services_harness.ll"
if [[ $size == 40x30 ]]; then
    # The harness has only fixed buffer-size immediates. The selected dimensions
    # and arity are validated above; never compile data supplied on the pipe.
    sed 's/3072/4800/g' "$service_ir" > "$scratch/services_harness.ll"
    service_ir="$scratch/services_harness.ll"
fi
unshare -Urn -- python3 "$proof_tools/compile_arm64_objects.py" "$llvm" "$scratch" "$service_ir"
if [[ -z $bionic ]]; then
    unshare -Urn -- python3 "$proof_tools/compile_arm64_objects.py" "$llvm" "$scratch" "$proof_tools/fixture-start.ll"
fi

# Compose the already tested public export lists for one synthetic libandroid.
python3 - "$repo" "$scratch/android.map" <<'PY'
from pathlib import Path
import re, sys
repo = Path(sys.argv[1])
symbols = []
for component in ("configuration", "native-window"):
    data = (repo / "tools" / (component + "-probe") / "src" / "exports.map").read_text()
    symbols.extend(re.findall(r"^\s+([A-Za-z][A-Za-z0-9_]*);$", data, re.MULTILINE))
if len(symbols) != 21 or len(set(symbols)) != 21:
    raise SystemExit("Unexpected combined libandroid symbols")
Path(sys.argv[2]).write_text("{\n  global:\n" + "".join(f"    {s};\n" for s in sorted(symbols)) + "  local: *;\n};\n")
PY
(
    cd -- "$fixture"
    shared=(-flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack)
    unshare -Urn -- "$lld" "${shared[@]}" --version-script="$repo/tools/liblog-probe/src/exports.map" \
        --soname liblog.so -o liblog.so "$scratch/liblog.o"
    unshare -Urn -- "$lld" "${shared[@]}" --version-script="$scratch/android.map" \
        --soname libandroid.so -o libandroid.so "$scratch/configuration.o" "$scratch/native-window.o"
    unshare -Urn -- "$lld" "${shared[@]}" --version-script="$source_dir/src/guest.map" \
        --soname libddb_render_guest.so -rpath '$ORIGIN' -o libddb_render_guest.so \
        "$scratch/guest.o" libandroid.so liblog.so
    if [[ -n $bionic ]]; then
        link_bionic_fixture "$bionic" "$harness" "$scratch/services_harness.o" libddb_render_guest.so
        readelf -W -l "$harness" | grep -F /system/bin/linker64 >/dev/null
    else
        unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined \
            --dynamic-linker /lib/ld-linux-aarch64.so.1 -e _start -z noexecstack \
            -rpath '$ORIGIN' -o "$harness" "$scratch/fixture-start.o" "$scratch/services_harness.o" \
            --no-allow-shlib-undefined -rpath-link "$fixture" libddb_render_guest.so "$cross/lib/libc.so.6"
    fi
    for file in "$harness" libddb_render_guest.so libandroid.so liblog.so; do
        readelf -h "$file" | grep -E 'Machine:.*AArch64' >/dev/null
    done
    readelf -d "$harness" | grep -F 'Shared library: [libddb_render_guest.so]' >/dev/null
    readelf -d libddb_render_guest.so | grep -F 'Shared library: [libandroid.so]' >/dev/null
    readelf -d libddb_render_guest.so | grep -F 'Shared library: [liblog.so]' >/dev/null
    for shim in libandroid.so liblog.so; do
        if readelf -d "$shim" | grep '(NEEDED)'; then
            echo 'Synthetic native-service shim unexpectedly has library dependencies' >&2
            exit 1
        fi
    done
)
run_guest() {
    if [[ -n $bionic ]]; then
        sandboxed_bionic "$1" "$harness" "$bionic"
    else
        sandboxed_qemu "$1" "$harness"
    fi
}

for repeat in 1 2 3; do
    run_guest "$fixture" < "$scratch/input.rgba" > "$scratch/output.rgba" 2> "$scratch/stderr"
    if [[ -n $bionic ]]; then
        # No full Android linkerconfig service is present in this fixed fixture.
        warning='linker: Warning: failed to find generated linker configuration from "/linkerconfig/ld.config.txt"'
        grep -Fvx -e "$warning" -e "WARNING: $warning" "$scratch/stderr" > "$scratch/unexpected" || [[ $? == 1 ]]
        test ! -s "$scratch/unexpected"
    else
        test ! -s "$scratch/stderr"
    fi
    cmp --silent "$scratch/input.rgba" "$scratch/output.rgba"
    checksum=$(sha256sum -- "$scratch/output.rgba")
    printf 'ARM64 native-service post %s: %s exact RGBA bytes, SHA-256 %s\n' "$repeat" "$bytes" "${checksum%% *}" >&2
done

# A bad loader graph must fail: no fallback to a host, system or external shim.
for omitted in libandroid.so liblog.so; do
    without="$scratch/without-${omitted%.so}"
    mkdir -- "$without"
    for file in "$harness" libddb_render_guest.so libandroid.so liblog.so; do
        if [[ $file != "$omitted" ]]; then cp -- "$fixture/$file" "$without/"; fi
    done
    status=0
    run_guest "$without" < "$scratch/input.rgba" > "$scratch/failure-output" 2> "$scratch/failure-error" || status=$?
    test ! -s "$scratch/failure-output"
    if [[ -n $bionic ]]; then
        test "$status" -eq 1
        grep -F "library \"$omitted\" not found" "$scratch/failure-error" >/dev/null
    else
        test "$status" -eq 127
        grep -F "$omitted: cannot open shared object file: No such file or directory" "$scratch/failure-error" >/dev/null
    fi
    printf 'Missing %s control: PASS\n' "$omitted" >&2
done

# The sole stdout content is the actual, independently verified guest output.
cat -- "$scratch/output.rgba"
