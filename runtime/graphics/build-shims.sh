#!/usr/bin/env bash
set -euo pipefail
umask 077
if [[ $# != 4 && $# != 5 ]]; then exit 1; fi
rustc=$(realpath -- "$1")
lld=$(realpath -- "$2")
bionic=$(realpath -- "$3")
out=$(realpath -- "$4")
mode=()
if [[ $# == 5 ]]; then
    [[ $5 == --interaction ]]
    mode=(--cfg authored_interaction)
fi
tools=$(cd -- "$(dirname -- "$0")/../../tools" && pwd)
source "$tools/translation-probe/fixture-support.sh"
source "$tools/bionic-probe/runtime-support.sh"
verify_bionic_fixture "$bionic"
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
flags=(--target=aarch64-linux-android --edition=2021 --crate-type=lib --emit=obj
    -C panic=abort -C relocation-model=pic -C opt-level=2 -D warnings)
for n in egl_guest gles_guest triangle_guest; do
    unshare -Urn -- "$rustc" "${flags[@]}" "${mode[@]}" "$tools/../runtime/graphics/src/$n.rs" -o "$out/$n.o"
done
shared=(-flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack -rpath '$ORIGIN')
unshare -Urn -- "$lld" "${shared[@]}" --soname libEGL.so -o "$out/libEGL.so" \
    "$out/egl_guest.o" "$bionic/lib64/bionic/libc.so"
unshare -Urn -- "$lld" "${shared[@]}" --soname libGLESv3.so -o "$out/libGLESv3.so" \
    "$out/gles_guest.o" "$out/libEGL.so" "$bionic/lib64/bionic/libc.so"
unshare -Urn -- "$rustc" --edition=2021 -D warnings -C panic=abort \
    "$tools/../runtime/graphics/src/host.rs" -o "$out/host-egl"
