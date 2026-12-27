#!/usr/bin/env bash
# Add a separately tested inflate library to an existing trusted NDK directory.
set -euo pipefail
umask 077
[[ $# == 5 ]] || { echo 'Usage: build.sh RUSTC LLD QEMU BIONIC NDK_DIR' >&2; exit 1; }
rustc=$(realpath "$1")
lld=$(realpath "$2")
qemu=$(realpath "$3")
bionic=$(realpath "$4")
out=$(realpath "$5")
here=$(cd "$(dirname "$0")" && pwd)
source "$here/../../tools/translation-probe/fixture-support.sh"
source "$here/../../tools/bionic-probe/runtime-support.sh"
verify_bionic_fixture "$bionic"
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
check_sha256 "$qemu" 73cc2584f119f9e74c85c0a8549dbb6fd104ae3897a06a7500797f9e5b4d0943
[[ -d "$out" && ! -e "$out/libz.so" && ! -L "$out/libz.so" && ! -e "$out/inflate.sha256" && ! -L "$out/inflate.sha256" ]]
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
mkdir "$scratch/guest"
export RUSTC="$rustc"
unshare -Urn -- "$(dirname "$rustc")/cargo" build --offline --locked --release \
    --manifest-path "$here/Cargo.toml" --target-dir "$scratch/build" --target aarch64-linux-android
unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
    --gc-sections --strip-all --soname libz.so --version-script "$here/exports.map" \
    -o "$scratch/guest/libz.so" --whole-archive "$scratch/build/aarch64-linux-android/release/libddb_android_zlib.a" \
    --no-whole-archive "$bionic/lib64/bionic/libc.so"
unshare -Urn -- clang --target=aarch64-linux-android -ffreestanding -O2 -Wall -Werror \
    -c "$here/probe.c" -o "$scratch/probe.o"
link_bionic_fixture "$bionic" "$scratch/guest/bionic_services_harness" "$scratch/probe.o" "$scratch/guest/libz.so"
sandboxed_bionic "$scratch/guest" bionic_services_harness "$bionic"
install -m 400 "$scratch/guest/libz.so" "$out/libz.so"
(cd "$out"; sha256sum libz.so > inflate.sha256)
