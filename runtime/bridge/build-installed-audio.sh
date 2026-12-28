#!/usr/bin/env bash
# Build the explicit bounded installed audio runtime; no hardware audio device.
set -euo pipefail
umask 077
[[ $# == 4 ]] || { echo 'Usage: build-installed-audio.sh RUSTC LLD BIONIC_ROOT NEW_OUT_DIR' >&2; exit 1; }
rustc=$(realpath -- "$1")
lld=$(realpath -- "$2")
bionic=$(realpath -- "$3")
out=$(realpath -m -- "$4")
here=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$here/../.." && pwd)
source "$repo/tools/translation-probe/fixture-support.sh"
source "$repo/tools/bionic-probe/runtime-support.sh"
bash "$here/build-installed-ndk.sh" "$rustc" "$lld" "$bionic" "$out"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
unshare -Urn -- "$rustc" --target=aarch64-linux-android --edition=2021 --crate-type lib --emit=obj \
    --cfg installed_audio -C panic=abort -C opt-level=2 -C relocation-model=pic -D warnings \
    "$repo/compat/opensles/src/lib.rs" -o "$scratch/audio.o"
unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
    --soname libOpenSLES.so --version-script "$here/src/installed_audio.exports" \
    -o "$out/libOpenSLES.so" "$scratch/audio.o" "$bionic/lib64/bionic/libc.so"
readelf -h "$out/libOpenSLES.so" | grep 'Machine:.*AArch64' >/dev/null
readelf -d "$out/libOpenSLES.so" | grep -F 'Library soname: [libOpenSLES.so]' >/dev/null
(cd "$out"; sha256sum -- libandroid.so liblog.so libOpenSLES.so > ndk-audio-v1.sha256)
chmod 400 "$out/"{libOpenSLES.so,ndk-audio-v1.sha256}
echo 'DDB explicit installed audio registry built: bounded asynchronous OpenSL PCM'
