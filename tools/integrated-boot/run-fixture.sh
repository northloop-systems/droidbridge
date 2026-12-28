#!/usr/bin/env bash
set -euo pipefail
umask 077

if [[ $# -lt 10 || $# -gt 14 ]]; then
    echo "Usage: $0 RUST_RUNNER SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR OUT_DIR QEMU_AARCH64 ARM64_SYSROOT LIBLLVM_19 RUST_LLD RUSTC [BIONIC_FIXTURE_ROOT [--gles [--interaction [--audio]]]]" >&2
    exit 1
fi
tools=$(cd -- "$(dirname -- "$0")/.." && pwd)
out=$(realpath -m "$5")
if [[ -e "$out" || -L "$out" ]]; then
    echo "Integrated fixture output must be a new directory." >&2
    exit 1
fi
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
candidate="$stage/verified-session"
publish() {
    # This final move happens only after every backend stage was verified.
    # Do not promise crash atomicity, particularly across filesystems.
    mv -T --no-clobber -- "$candidate" "$out"
    [[ ! -e "$candidate" && -d "$out" ]]
}

bionic_args=()
bionic_output=()
if [[ $# -ge 11 ]]; then
    bionic_args=("${11}")
    bionic_output=(--bionic "${11}")
fi
frame_name=frame.rgba
backend='Rust raster'
if [[ $# -ge 12 ]]; then
    [[ ${12} == --gles ]]
    bionic_args+=(--gles)
    if [[ $# -ge 13 ]]; then
        [[ ${13} == --interaction ]]
        bionic_args+=(--interaction)
        if [[ $# == 14 ]]; then
            [[ ${14} == --audio ]]
            bionic_args+=(--audio)
        fi
    fi
    frame_name=gles-frame.rgba
    backend='host EGL/GLES3 draw'
fi
expected=e85dd84829340ec2bf517f8062d616137e034593b7a4a4e1267c123233745e92
bash "$tools/../runtime/android/run-managed-boot-fixture.sh" "$1" "$2" "$3" "$4" "$candidate" "$6" "$7" "$8" "$9" "${10}" "${bionic_args[@]}"
if [[ $# -ge 13 ]]; then
    for number in 1 4; do
        surface_args=()
        if [[ $number == 4 ]]; then surface_args=(--size 40x30); fi
        frame="$candidate/session-frames/frame-$number.rgba"
        posted="$candidate/native-post-$number.rgba"
        bash "$tools/native-services-probe/run-qemu-native-services-fixture.sh" \
            "$6" "$7" "$8" "$9" "${10}" "${bionic_output[@]}" "${surface_args[@]}" < "$frame" > "$posted"
        cmp "$frame" "$posted"
    done
    publish
    printf 'DDB persistent signed Activity: four GLES readbacks, 32x24 and 40x30 Bionic native-window posts verified.\n'
    exit 0
fi
if [[ $frame_name == gles-frame.rgba ]]; then
    expected=f5c6c58981062b1a49f923ac1a1a20701993e0c499a71f5351946f8c216da9a2
fi
bash "$tools/native-services-probe/run-qemu-native-services-fixture.sh" \
    "$6" "$7" "$8" "$9" "${10}" "${bionic_output[@]}" < "$candidate/$frame_name" > "$candidate/native-post.rgba"
cmp "$candidate/$frame_name" "$candidate/native-post.rgba"
printf '%s  %s\n' "$expected" "$candidate/native-post.rgba" | sha256sum -c -
publish
printf 'DDB authored APK → Activity → live ARM64 JNI → %s → ARM64 native window: 3,072 bytes match.\n' "$backend"
