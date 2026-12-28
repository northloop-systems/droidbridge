#!/usr/bin/env bash
# Build a separate diagnostic registry. Never overwrite the installed renderer.
set -euo pipefail
[[ $# == 4 ]] || { echo "Usage: $0 COMBINED_REGISTRY NEW_DIR RUST_LLD BIONIC_ROOT" >&2; exit 2; }
src=$(cd "$(dirname "$0")" && pwd)
registry=$(realpath "$1")
out=$2
umask 077
(cd "$registry" && sha256sum -c ndk-combined-v1.sha256)
mkdir "$out"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
clang --target=aarch64-linux-android -O2 -fPIC -ffreestanding -c "$src/capture.c" -o "$tmp/gles.o"
"$3" -flavor gnu -shared -z defs --soname libGLESv2.so -o "$out/libGLESv2.so" \
    "$tmp/gles.o" "$4/lib64/bionic/libc.so"
for lib in libandroid.so liblog.so libEGL.so libGLESv3.so host-egl libOpenSLES.so libmediandk.so libz.so inflate.sha256; do
    cp -- "$registry/$lib" "$out/$lib"
done
cd "$out"
sha256sum libandroid.so liblog.so libEGL.so libGLESv2.so libGLESv3.so host-egl libOpenSLES.so libmediandk.so > ndk-combined-v1.sha256
chmod 400 libGLESv2.so ndk-combined-v1.sha256
