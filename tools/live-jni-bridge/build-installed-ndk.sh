#!/usr/bin/env bash
# Build only the NDK services actually supported by the installed scalar session.
set -euo pipefail
umask 077
[[ $# == 4 ]] || { echo 'Usage: build-installed-ndk.sh RUSTC LLD BIONIC_ROOT NEW_OUT_DIR' >&2; exit 1; }
rustc=$(realpath -- "$1")
lld=$(realpath -- "$2")
bionic=$(realpath -- "$3")
out=$(realpath -m -- "$4")
here=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$here/../.." && pwd)
source "$repo/tools/translation-probe/fixture-support.sh"
source "$repo/tools/bionic-probe/runtime-support.sh"
verify_bionic_fixture "$bionic"
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955
mkdir -m 700 "$out"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
guest=(--edition=2021 --target=aarch64-linux-android --crate-type lib --emit=obj -D warnings
       -C panic=abort -C relocation-model=pic -C opt-level=2)
shared=(-flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack)
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_installed_log "$here/src/installed_liblog.rs" -o "$scratch/log.o"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_installed_config "$repo/compat/configuration/src/lib.rs" -o "$scratch/config.o"
unshare -Urn -- clang --target=aarch64-linux-android -ffreestanding -fPIC -O2 -Wall -Werror \
    -c "$here/src/log_format.c" -o "$scratch/log_format.o"
sed '/global:/a\        __android_log_print;\n        __android_log_vprint;' \
    "$repo/tools/liblog-probe/src/exports.map" > "$scratch/log.map"
unshare -Urn -- "$lld" "${shared[@]}" --version-script="$scratch/log.map" \
    --soname liblog.so -o "$out/liblog.so" "$scratch/log.o" "$scratch/log_format.o" "$bionic/lib64/bionic/libc.so"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_installed_looper "$repo/compat/looper/src/lib.rs" -o "$scratch/looper.o"
# AAsset symbols use the installed general worker's independently inherited
# authenticated pipe and exact validated Java reference. Without that scope,
# conversion returns NULL; older scalar calls cannot fabricate a manager.
unshare -Urn -- "$rustc" --edition=2021 --target=aarch64-linux-android --crate-type staticlib \
    --cfg installed_asset_lib -D warnings -C panic=abort -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_installed_assets "$repo/compat/assets-abi/src/lib.rs" -o "$scratch/assets.a"
python3 -I - "$repo" "$scratch/android.map" <<'PY2'
from pathlib import Path
import re, sys
repo, out = map(Path, sys.argv[1:])
configuration = re.findall(r"^\s+([A-Za-z][A-Za-z0-9_]*);$", (repo/"tools/configuration-probe/src/exports.map").read_text(), re.M)
assets = (repo/"tools/live-jni-bridge/src/installed_assets.exports").read_text().splitlines()
looper = re.findall(r"^\s+([A-Za-z][A-Za-z0-9_]*);$", (repo/"compat/looper/exports.map").read_text(), re.M)
symbols = configuration + assets + looper
assert len(assets) == 22 and len(looper) == 9 and len(symbols) == len(set(symbols)) == 41
assert all(re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", name) for name in symbols)
out.write_text("{\n  global:\n" + "".join("    "+name+";\n" for name in sorted(symbols)) + "  local: *;\n};\n")
PY2
unshare -Urn -- "$lld" "${shared[@]}" --version-script="$scratch/android.map" \
    --soname libandroid.so -o "$out/libandroid.so" "$scratch/config.o" "$scratch/looper.o" \
    --whole-archive "$scratch/assets.a" --no-whole-archive "$bionic/lib64/bionic/libc.so"
for module in liblog.so libandroid.so; do
    readelf -h "$out/$module" | grep -E 'Machine:.*AArch64' >/dev/null
    readelf -d "$out/$module" | grep -F "Library soname: [$module]" >/dev/null
done
(cd "$out"; sha256sum -- libandroid.so liblog.so > ndk-scalar-v1.sha256)
chmod 400 "$out/"{libandroid.so,liblog.so,ndk-scalar-v1.sha256}
echo 'DDB installed scalar NDK registry built: liblog (bounded stderr), libandroid (AConfiguration, ALooper and scoped installed AAsset)'
