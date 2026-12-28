#!/usr/bin/env bash
# Build installed Surface registry; --combined adds separately routed audio and native asset scopes.
set -euo pipefail
umask 077
[[ $# == 4 || ( $# == 5 && $5 == --combined ) ]] || { echo 'Usage: build-installed-surface.sh RUSTC LLD BIONIC_ROOT NEW_OUT_DIR [--combined]' >&2; exit 1; }
rustc=$(realpath -- "$1")
lld=$(realpath -- "$2")
bionic=$(realpath -- "$3")
out=$(realpath -m -- "$4")
here=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$here/../.." && pwd)
combined=()
if [[ $# == 5 ]]; then combined=(--cfg installed_combined); fi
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
bash "$here/build-installed-ndk.sh" "$rustc" "$lld" "$bionic" "$scratch/scalar"
cp "$scratch/scalar/liblog.so" "$out/"
guest=(--edition=2021 --target=aarch64-linux-android --crate-type lib --emit=obj -D warnings
       -C panic=abort -C relocation-model=pic -C opt-level=2)
shared=(-flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack -rpath '$ORIGIN')
for component in native-window configuration; do
    unshare -Urn -- "$rustc" "${guest[@]}" --crate-name "ddb_${component//-/_}" \
        "$repo/compat/$component/src/lib.rs" -o "$scratch/$component.o"
done
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_installed_looper "$repo/compat/looper/src/lib.rs" -o "$scratch/looper.o"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_installed_surface "$here/src/installed_surface.rs" -o "$scratch/surface.o"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_installed_sensors "$here/src/sensors.rs" -o "$scratch/sensors.o"
unshare -Urn -- "$rustc" --edition=2021 --target=aarch64-linux-android --crate-type staticlib \
    --cfg installed_asset_lib -D warnings -C panic=abort -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_installed_assets "$repo/compat/assets-abi/src/lib.rs" -o "$scratch/assets.a"
# Keep legacy proof factory/readback internals hidden. Only the exact Android
# API and the scoped private worker/EGL bridge symbols are available.
python3 -I - "$repo" "$scratch/android.map" <<'PY'
from pathlib import Path
import re, sys
repo, out = map(Path, sys.argv[1:])
symbols = []
for component in ("configuration", "native-window"):
    for name in re.findall(r"^\s+([A-Za-z][A-Za-z0-9_]*);$", (repo/"tools"/(component+"-probe")/"src"/"exports.map").read_text(), re.M):
        if not name.startswith("ddb_"): symbols.append(name)
symbols.extend(("ANativeWindow_fromSurface","ddb_surface_scope_begin","ddb_surface_scope_end",
                "ddb_surface_egl_acquire","ddb_surface_egl_release","ddb_surface_egl_post",
                "ddb_surface_persistent_begin","ddb_surface_persistent_end","ddb_surface_persistent_finish","ddb_surface_scope_active","ddb_window_resize"))
assets = (repo/"runtime/bridge/src/installed_assets.exports").read_text().splitlines()
assert len(assets) == 22 and all(re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*", name) for name in assets)
looper = re.findall(r"^\s+([A-Za-z][A-Za-z0-9_]*);$", (repo/"compat/looper/exports.map").read_text(), re.M)
assert len(looper) == 9
symbols.extend(assets)
symbols.extend(looper)
symbols.extend(re.findall(r'pub (?:unsafe )?extern "C" fn (ASensor\w+)\(', (repo/"runtime/bridge/src/sensors.rs").read_text()))
assert len(symbols) == len(set(symbols)) == 75
out.write_text("{\n  global:\n" + "".join("    "+s+";\n" for s in sorted(symbols)) + "  local: *;\n};\n")
PY
unshare -Urn -- "$lld" "${shared[@]}" --version-script="$scratch/android.map" --soname libandroid.so \
    -o "$out/libandroid.so" "$scratch/native-window.o" "$scratch/configuration.o" "$scratch/surface.o" "$scratch/looper.o" "$scratch/sensors.o" \
    --whole-archive "$scratch/assets.a" --no-whole-archive "$bionic/lib64/bionic/libc.so"
gles="$repo/runtime/graphics"
unshare -Urn -- "$rustc" "${guest[@]}" --cfg installed_surface "${combined[@]}" --crate-name ddb_egl_guest "$gles/src/egl_guest.rs" -o "$scratch/egl.o"
unshare -Urn -- "$rustc" "${guest[@]}" "${combined[@]}" --crate-name ddb_gles_guest "$gles/src/gles_guest.rs" -o "$scratch/gles.o"
unshare -Urn -- "$lld" "${shared[@]}" --soname libEGL.so -o "$out/libEGL.so" \
    "$scratch/egl.o" "$out/libandroid.so" "$bionic/lib64/bionic/libc.so"
unshare -Urn -- "$lld" "${shared[@]}" --soname libGLESv3.so -o "$out/libGLESv3.so" \
    "$scratch/gles.o" "$out/libEGL.so" "$bionic/lib64/bionic/libc.so"
# Unity and other native engines dlopen the Android GLESv2 soname rather than
# linking libGLESv3 directly. Ship the same guest shim under both names.
unshare -Urn -- "$lld" "${shared[@]}" --soname libGLESv2.so -o "$out/libGLESv2.so" \
    "$scratch/gles.o" "$out/libEGL.so" "$bionic/lib64/bionic/libc.so"
unshare -Urn -- "$rustc" --edition=2021 -D warnings -C panic=abort "$gles/src/host.rs" -o "$out/host-egl"
for module in liblog.so libandroid.so libEGL.so libGLESv2.so libGLESv3.so; do
    readelf -h "$out/$module" | grep -E 'Machine:.*AArch64' >/dev/null
    readelf -d "$out/$module" | grep -F "Library soname: [$module]" >/dev/null
done
(cd "$out"; sha256sum -- libandroid.so liblog.so libEGL.so libGLESv2.so libGLESv3.so host-egl > ndk-surface-v1.sha256)
chmod 400 "$out/"{libandroid.so,liblog.so,libEGL.so,libGLESv2.so,libGLESv3.so,ndk-surface-v1.sha256}
chmod 500 "$out/host-egl"
if [[ $# == 5 ]]; then
    unshare -Urn -- "$rustc" "${guest[@]}" --cfg installed_audio --cfg installed_combined \
        --crate-name ddb_installed_audio "$repo/compat/opensles/src/lib.rs" -o "$scratch/audio.o"
    unshare -Urn -- "$lld" "${shared[@]}" --soname libOpenSLES.so --version-script "$here/src/installed_audio.exports" \
        -o "$out/libOpenSLES.so" "$scratch/audio.o" "$bionic/lib64/bionic/libc.so"
    readelf -h "$out/libOpenSLES.so" | grep 'Machine:.*AArch64' >/dev/null
    readelf -d "$out/libOpenSLES.so" | grep -F 'Library soname: [libOpenSLES.so]' >/dev/null
    unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_media_format "$repo/compat/media-format/src/lib.rs" -o "$scratch/media.o"
    unshare -Urn -- "$lld" "${shared[@]}" --soname libmediandk.so -o "$out/libmediandk.so" "$scratch/media.o" "$bionic/lib64/bionic/libc.so"
    (cd "$out"; sha256sum -- libandroid.so liblog.so libEGL.so libGLESv2.so libGLESv3.so host-egl libOpenSLES.so libmediandk.so > ndk-combined-v1.sha256)
    chmod 400 "$out/"{libGLESv2.so,libOpenSLES.so,libmediandk.so,ndk-combined-v1.sha256}
    rm -- "$out/ndk-surface-v1.sha256"
    echo 'DDB installed combined registry built: native assets, dedicated Surface and OpenSL transports'
else
    echo 'DDB installed Surface registry built: actual scoped native window/Mesa EGL/GLES, config and log'
fi
