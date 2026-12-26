#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C
if [[ $# != 7 ]]; then
  echo "Usage: $0 QEMU_AARCH64 GLIBC_SYSROOT LIBLLVM_19 RUST_LLD RUSTC BIONIC_FIXTURE_ROOT NEW_OUTPUT_DIR" >&2
  exit 1
fi
qemu=$(realpath -- "$1")
cross=$(realpath -- "$2")
llvm=$(realpath -- "$3")
lld=$(realpath -- "$4")
rustc=$(realpath -- "$5")
bionic=$(realpath -- "$6")
output=$(realpath -m -- "$7")
tools=$(cd -- "$(dirname -- "$0")/.." && pwd)
repo=$(cd -- "$tools/.." && pwd)
source "$tools/translation-probe/fixture-support.sh"
source "$tools/bionic-probe/runtime-support.sh"
verify_qemu_probe_inputs
verify_bionic_fixture "$bionic"
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955
if [[ -e "$output" || -L "$output" ]]; then
  echo 'Fixture output must be a new directory.' >&2
  exit 1
fi
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/fixture" "$stage/missing"
fixture="$stage/fixture"
common=(--target=aarch64-linux-android --edition=2021 -C panic=abort -C relocation-model=pic -C opt-level=2 -D warnings)
{ printf '#![no_std]\n'; cat "$repo/compat/opensles/src/abi.rs"; } > "$stage/abi.rs"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_sl_abi --crate-type rlib   "$stage/abi.rs" -o "$stage/libddb_sl_abi.rlib"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_opensles --crate-type lib --emit=obj   "$repo/compat/opensles/src/lib.rs" -o "$stage/opensles.o"
unshare -Urn -- "$rustc" "${common[@]}" --crate-name ddb_audio_guest --crate-type staticlib   --extern "ddb_sl_abi=$stage/libddb_sl_abi.rlib" "$tools/opensles-probe/src/guest.rs" -o "$stage/libddb_audio_guest.a"
unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack   --soname libOpenSLES.so --version-script "$tools/opensles-probe/src/exports.map"   -o "$fixture/libOpenSLES.so" "$stage/opensles.o" "$bionic/lib64/bionic/libc.so"
link_bionic_fixture "$bionic" "$fixture/bionic_audio_harness" "$stage/libddb_audio_guest.a" "$fixture/libOpenSLES.so"
readelf -W -l "$fixture/bionic_audio_harness" | grep -F /system/bin/linker64 >/dev/null
readelf -h "$fixture/bionic_audio_harness" | grep -E 'Machine:.*AArch64' >/dev/null
readelf -h "$fixture/libOpenSLES.so" | grep -E 'Machine:.*AArch64' >/dev/null
readelf -d "$fixture/bionic_audio_harness" | grep -F 'Shared library: [libOpenSLES.so]' >/dev/null
readelf -d "$fixture/libOpenSLES.so" | grep -F 'Shared library: [libc.so]' >/dev/null
# The host-side driver uses the identical bounded AudioCapture decoder offered
# to DDB's session supervisor; only the test callback receipt is fixture-specific.
unshare -Urn -- "$rustc" --edition=2021 -D warnings -C panic=abort --crate-name ddb_opensles \
  --crate-type rlib --cfg 'feature="host"' "$repo/compat/opensles/src/lib.rs" -o "$stage/libddb_opensles.rlib"
unshare -Urn -- "$rustc" --edition=2021 -D warnings -C panic=abort \
  --extern "ddb_opensles=$stage/libddb_opensles.rlib" "$tools/opensles-probe/src/host.rs" -o "$stage/host"
child="$tools/opensles-probe/guest-child.sh"
guest_args=("$qemu" "$cross" "$llvm" "$lld" "$bionic")
warning='linker: Warning: failed to find generated linker configuration from "/linkerconfig/ld.config.txt"'
for run in 1 2 3; do
    unshare -Urn -- "$stage/host" positive "$stage/run-$run.bin" "$stage/run-$run.wav" \
      "$child" "${guest_args[@]}" "$fixture" 2>"$stage/run-$run.err"
    grep -Fvx -e "$warning" -e "WARNING: $warning" "$stage/run-$run.err" > "$stage/unexpected" || [[ $? == 1 ]]
    test ! -s "$stage/unexpected"
    unshare -Urn -- python3 "$tools/opensles-probe/verify-audio.py" "$stage/run-$run.bin" "$stage/run-$run.wav"
    cmp "$stage/run-1.bin" "$stage/run-$run.bin"
    cmp "$stage/run-1.wav" "$stage/run-$run.wav"
done
unshare -Urn -- "$stage/host" reject "$stage/nack.bin" "$stage/nack.wav" \
  "$child" "${guest_args[@]}" "$fixture" 2>"$stage/nack.err"
test ! -e "$stage/nack.bin" && test ! -e "$stage/nack.wav"
unshare -Urn -- "$stage/host" stall "$stage/stall.bin" "$stage/stall.wav" \
  "$child" "${guest_args[@]}" "$fixture" 2>"$stage/stall.err"
test ! -e "$stage/stall.bin" && test ! -e "$stage/stall.wav"
# Unsupported PCM and overflow are independent negative runs: no wave or records.
for mode in F O; do
    status=0
    printf '%s' "$mode" | bash "$child" "${guest_args[@]}" "$fixture" >"$stage/$mode.bin" 2>"$stage/$mode.err" || status=$?
    if [[ $mode == F ]]; then test "$status" -eq 31; else test "$status" -eq 32; fi
    test ! -s "$stage/$mode.bin"
    echo "Negative $mode: exit $status, no PCM or callbacks"
done
cp "$fixture/bionic_audio_harness" "$stage/missing/"
status=0
printf P | bash "$child" "${guest_args[@]}" "$stage/missing" >"$stage/missing.bin" 2>"$stage/missing.err" || status=$?
test "$status" -eq 1 && test ! -s "$stage/missing.bin"
grep -F 'library "libOpenSLES.so" not found' "$stage/missing.err" >/dev/null
echo 'Missing libOpenSLES.so control: real Bionic loader refused, no output'
mkdir -m700 "$output"
cp "$stage/run-1.bin" "$output/receipt.bin"
cp "$stage/run-1.wav" "$output/fixture.wav"
printf 'DDB authored OpenSL ES playback fixture: three exact offline PCM/callback receipts; no speaker.\n'
