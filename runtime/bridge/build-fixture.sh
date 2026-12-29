#!/usr/bin/env bash
set -euo pipefail
umask 077
export DDB_FIXTURE_CLASS="${DDB_FIXTURE_CLASS:-org/northloop/ddb/fixture/BootActivity}"
export DDB_FIXTURE_METHOD="${DDB_FIXTURE_METHOD:-nativeBridge}"
fixture_lib="${DDB_FIXTURE_LIB:-libddb_fixture_jni.so}"
[[ $fixture_lib =~ ^lib[A-Za-z0-9_]+\.so$ ]]
asset_pipes=false
if [[ ${1:-} == --asset-pipes ]]; then
    shift
    asset_pipes=true
fi
if [[ $# -lt 5 || $# -gt 9 ]]; then
    echo "Usage: $0 [--asset-pipes] ARM64_SYSROOT LIBLLVM_19 LLD RUSTC OUT_DIR [BIONIC_FIXTURE_ROOT [--gles [--interaction [--audio]]]]" >&2
    exit 1
fi
cross=$(realpath "$1")
llvm=$(realpath "$2")
lld=$(realpath "$3")
rustc=$(realpath "$4")
out=$(realpath -m "$5")
source_dir=$(cd -- "$(dirname -- "$0")" && pwd)
repo=$(cd -- "$source_dir/../.." && pwd)
proof="$repo/tools/translation-probe"
source "$proof/fixture-support.sh"
source "$repo/tools/bionic-probe/runtime-support.sh"
bionic=
gles=false
audio=false
interaction=()
if [[ $# == 9 ]]; then
    [[ $9 == --audio ]]
    audio=true
fi
if [[ $# -ge 8 ]]; then
    [[ $8 == --interaction ]]
    interaction=(--interaction)
fi
if [[ $# -ge 7 ]]; then
    [[ $7 == --gles ]]
    gles=true
fi
if [[ $# -ge 6 ]]; then
    bionic=$(realpath -- "$6")
    verify_bionic_fixture "$bionic"
fi
check_sha256 "$llvm" 3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a
check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
stdlib=$(unshare -Urn -- "$rustc" --print target-libdir --target aarch64-linux-android)
check_sha256 "$stdlib/libcore-6f8b00eca5564f3a.rlib" a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955
check_sha256 "$cross/lib/libc.so.6" ce67859ef338d8558a7fd7cff9a1effe5677ff9f7eea90641a2c051c51fab7ac
mkdir -m 700 "$out"
fixture_config=()
fixture_objects=()
guest_config=()
if [[ $gles == true ]]; then
    bash "$repo/runtime/graphics/build-shims.sh" "$rustc" "$lld" "$bionic" "$out" "${interaction[@]}"
    fixture_config=(--cfg authored_gles)
    if [[ ${#interaction[@]} == 1 ]]; then
        guest_config=(--cfg authored_interaction)
        fixture_config+=("${guest_config[@]}")
    fi
    fixture_objects=("$out/triangle_guest.o" "$out/libEGL.so" "$out/libGLESv3.so")
    if [[ $audio == true ]]; then
        bash "$repo/runtime/bridge/build-audio.sh" "$rustc" "$lld" "$bionic" "$out"
        fixture_config+=(--cfg authored_audio)
        fixture_objects+=("$out/audio_guest.o" "$out/libOpenSLES.so" "$bionic/lib64/bionic/libc.so")
    fi
fi

host=(--edition=2021 -D warnings -C panic=abort)
guest=("${host[@]}" --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2)
guest_assets=()
if [[ ${DDB_AUTHORED_NATIVE_DEPS:-0} == 1 ]]; then
    [[ $asset_pipes == true && -n $bionic ]]
    unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_fixture_helper --crate-type lib --emit=obj \
        "$source_dir/src/fixture_helper.rs" -o "$out/fixture_helper.o"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --soname libddb_fixture_helper.so -o "$out/libddb_fixture_helper.so" "$out/fixture_helper.o"
    fixture_config+=(--cfg authored_native_deps)
    fixture_objects+=("$out/libddb_fixture_helper.so")
fi
if [[ $asset_pipes == true ]]; then
    unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_asset_abi --crate-type rlib \
        "$repo/compat/assets-abi/src/lib.rs" -o "$out/libddb_asset_abi.rlib"
    guest_assets=(--extern "ddb_asset_abi=$out/libddb_asset_abi.rlib")
    guest_config+=(--cfg authored_assets)
    fixture_config+=(--cfg authored_assets)
    if [[ -n $bionic ]]; then
        fixture_objects+=("$bionic/lib64/bionic/libc.so")
    else
        fixture_objects+=("$cross/lib/libc.so.6")
    fi
fi
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_fixture_jni --crate-type rlib \
    "$source_dir/src/abi.rs" -o "$out/libddb_host_jni.rlib"
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_live_jni --crate-type cdylib \
    --extern "ddb_fixture_jni=$out/libddb_host_jni.rlib" "$source_dir/src/host.rs" -o "$out/libddb_live_jni.so"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_fixture_jni --crate-type rlib \
    "$source_dir/src/abi.rs" -o "$out/libddb_guest_jni.rlib"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_system --crate-type rlib "$repo/runtime/system/src/lib.rs" -o "$out/libddb_system.rlib"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_guest --crate-type staticlib "${guest_config[@]}" "${guest_assets[@]}" --extern "ddb_system=$out/libddb_system.rlib" \
    --extern "ddb_fixture_jni=$out/libddb_guest_jni.rlib" "$source_dir/src/guest.rs" -o "$out/libddb_guest.a"
unshare -Urn -- "$rustc" "${guest[@]}" --crate-name ddb_fixture --crate-type lib --emit=obj "${fixture_config[@]}" \
    --extern "ddb_fixture_jni=$out/libddb_guest_jni.rlib" "$source_dir/src/fixture_library.rs" -o "$out/fixture_library.o"
if [[ -n $bionic ]]; then
    link_bionic_fixture "$bionic" "$out/bionic_jni_harness" "$out/libddb_guest.a"
    readelf -W -l "$out/bionic_jni_harness" | grep -F /system/bin/linker64 >/dev/null
else
    unshare -Urn -- python3 "$proof/compile_arm64_objects.py" "$llvm" "$out" "$proof/fixture-start.ll"
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux --no-undefined \
        --dynamic-linker /lib/ld-linux-aarch64.so.1 -e _start -z noexecstack \
        -o "$out/linux_jni_harness" "$out/fixture-start.o" "$out/libddb_guest.a" "$cross/lib/libc.so.6"
fi
unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
    -rpath '$ORIGIN' --soname "$fixture_lib" -o "$out/$fixture_lib" \
    "$out/fixture_library.o" "${fixture_objects[@]}"
if [[ $gles == true ]]; then
    readelf -d "$out/$fixture_lib" | grep -F 'Shared library: [libEGL.so]' >/dev/null
    readelf -d "$out/$fixture_lib" | grep -F 'Shared library: [libGLESv3.so]' >/dev/null
fi
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_runtime_session --crate-type rlib \
    "$repo/src/runtime_session.rs" -o "$out/libddb_runtime_session.rlib"
unshare -Urn -- "$rustc" "${host[@]}" --crate-name ddb_opensles --crate-type rlib \
    --cfg 'feature="host"' "$repo/compat/opensles/src/lib.rs" -o "$out/libddb_opensles.rlib"
unshare -Urn -- "$rustc" "${host[@]}" --extern "ddb_runtime_session=$out/libddb_runtime_session.rlib" \
    --extern "ddb_opensles=$out/libddb_opensles.rlib" --extern "ddb_fixture_jni=$out/libddb_host_jni.rlib" "$source_dir/src/supervisor.rs" -o "$out/supervisor"
if [[ $audio == true ]]; then
    readelf -d "$out/$fixture_lib" | grep -F 'Shared library: [libOpenSLES.so]' >/dev/null
fi
readelf -h "$out/libddb_live_jni.so" | grep 'Machine:.*X86-64' >/dev/null
readelf -h "$out/$fixture_lib" | grep 'Machine:.*AArch64' >/dev/null
readelf --dyn-syms --wide "$out/$fixture_lib" | grep -E '[[:space:]]JNI_OnLoad$' >/dev/null
if readelf --dyn-syms --wide "$out/$fixture_lib" | grep -q 'Java_'; then
    echo "Unexpected static JNI export" >&2
    exit 1
fi
