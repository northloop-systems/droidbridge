#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C
if [[ $# != 5 ]]; then
    echo "Usage: $0 AOSP_RUNTIME_APEX NDK_CRT_BEGIN NDK_CRT_END TRUSTED_DEBUGFS NEW_OUTPUT_DIR" >&2
    exit 1
fi
apex=$(realpath -- "$1")
begin=$(realpath -- "$2")
end=$(realpath -- "$3")
debugfs=$(realpath -- "$4")
out=$(realpath -m -- "$5")
tools=$(cd -- "$(dirname -- "$0")/.." && pwd)
source "$tools/translation-probe/fixture-support.sh"
source "$tools/bionic-probe/runtime-support.sh"
check_sha256 "$apex" 83bf0dce249728dae48149b80d28b48115c54adad95a352120d58a6ac669d1fc
check_sha256 "$begin" ee648dc6df589fcd340ca31bface017523496b7dd06bc374f9326d495bb5e328
check_sha256 "$end" 2f89520a87eda055c7f2d5c0596c7709f2db21dfd31f12ab4fd1aecb4d1cb77f
if [[ -e "$out" || -L "$out" ]]; then
    echo 'Fixture output must be a new directory.' >&2
    exit 1
fi
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
apex_image="$stage/apex_payload.img"
unshare -Urn -- unzip -p "$apex" apex_payload.img > "$apex_image"
test "$(stat -c %s -- "$apex_image")" = 13783040
mkdir -p -- "$stage/output/bin" "$stage/output/lib64/bionic"
(
    cd -- "$stage/output"
    for file in bin/linker64 lib64/bionic/libc.so lib64/bionic/libdl.so lib64/bionic/libm.so; do
        # debugfs defaults to read-only; no kernel mount or privileges are used.
        unshare -Urn -- timeout 5s "$debugfs" -R "dump /$file $file" "$apex_image"
    done
)
chmod 500 -- "$stage/output/bin/linker64"
test -s "$stage/output/lib64/bionic/libm.so"
cp -- "$begin" "$stage/output/crtbegin_dynamic.o"
cp -- "$end" "$stage/output/crtend_android.o"
unshare -Urn -- unzip -p "$apex" assets/NOTICE.html.gz > "$stage/output/NOTICE.html.gz"
unshare -Urn -- gzip --test -- "$stage/output/NOTICE.html.gz"
verify_bionic_fixture "$stage/output"
mkdir -m 700 -- "$out"
cp -r -- "$stage/output"/. "$out/"
printf 'Prepared private image of the pinned official AOSP Android 14 arm64 Bionic linker and libraries.\n'
