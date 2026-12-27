#!/usr/bin/env bash
set -euo pipefail
umask 077
sdk=$(realpath "$1")
platform=$(realpath "$2")
converter=$(realpath "$3")
reader=$(realpath "$4")
renderer=$(realpath "$5")
qemu=$(realpath "$6")
cross=$(realpath "$7")
llvm=$(realpath "$8")
lld=$(realpath "$9")
rustc=$(realpath "${10}")
bionic=$(realpath "${11}")
here=$(cd "$(dirname "$0")" && pwd)
launch="$here/../../run-signed-apk.sh"
bridge="$here/../../../live-jni-bridge"
repo=$(realpath "$here/../../../..")
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir -p app dex assets/fixture
printf '\021\042\063' > assets/fixture/color.bin
printf "developer signed split marker\n" > assets/fixture/marker.txt
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
bash "$bridge/build-installed-surface.sh" "$rustc" "$lld" "$bionic" "$stage/ndk" --combined
common=(--edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2)
"$rustc" "${common[@]}" --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
{ printf '#![no_std]\n'; cat "$repo/compat/opensles/src/abi.rs"; } > sl_abi.rs
"$rustc" "${common[@]}" --crate-name ddb_sl_abi --crate-type rlib sl_abi.rs -o libdeveloper_sl.rlib
for spec in assets:external-native-assets surface:external-surface audio:external-audio; do
    kind=${spec%%:*}; source=${spec#*:}
    sed "s/fn JNI_OnLoad(/fn ddb_register_$kind(/" "$here/../$source/native.rs" > "$kind.rs"
    "$rustc" "${common[@]}" --crate-name "external_$kind" --crate-type lib --emit=obj \
        --extern ddb_fixture_jni=libdeveloperjni.rlib --extern ddb_sl_abi=libdeveloper_sl.rlib "$kind.rs" -o "$kind.o"
done
"$rustc" "${common[@]}" --crate-name external_combined --crate-type lib --emit=obj \
    --extern ddb_fixture_jni=libdeveloperjni.rlib "$here/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so \
    -rpath '$ORIGIN' -o libexternal_entry.so native.o assets.o surface.o audio.o "$stage/ndk/libmediandk.so" \
    "$stage/ndk/libandroid.so" "$stage/ndk/libEGL.so" "$stage/ndk/libGLESv3.so" "$stage/ndk/libOpenSLES.so" "$bionic/lib64/bionic/libc.so"
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/CombinedActivity.java" \
    "$here/../external-native-assets/NativeAssets.java" "$here/../external-surface/SurfaceRenderer.java" \
    "$here/../external-audio/AudioBridge.java" "$here/../normal-load/NativeApplication.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalCombinedDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() {
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"
}
sign assets
for control in normal null-asset null-surface leak; do
    sed "s/android:value=\"normal\"/android:value=\"$control\"/" "$here/AndroidManifest.xml" > "$control.xml"
    "$sdk/aapt2" link -I "$platform" --manifest "$control.xml" -o "$control.apk"
    python3 -I - "$control.apk" <<'PY'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as apk:
    apk.write("dex/classes.dex", "classes.dex")
    apk.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY
    sign "$control"
done
cert=$("${signer[@]}" verify --print-certs normal.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum *.signed.apk)
if [[ -n ${DDB_EXTERNAL_TEST_RECEIPT_DIR:-} ]]; then
    mkdir -m 700 -- "$DDB_EXTERNAL_TEST_RECEIPT_DIR"
    cp -- *.signed.apk "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"
    chmod 400 "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"*.apk
    printf '%s\n' "$cert" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/cert.sha256"
    printf '%s\n' "$before" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/SHA256SUMS"
fi
mode=(--native-class-budget=30000 --ndk-combined-v1 "$stage/ndk" 16777216 --installed-general-combined libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
bash "$launch" "${mode[@]}" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
python3 - <<'PY'
from pathlib import Path
import struct, wave
output = Path("normal-out")
expected = b"".join(struct.pack("<hh", (((i*31+k*17+17)%257)-128)*7,
    (((i*13+k*23+17)%251)-125)*5) for k in range(1,7) for i in range(480))
with wave.open(str(output / "audio.wav"), "rb") as wav:
    assert (wav.getnchannels(),wav.getsampwidth(),wav.getframerate(),wav.getnframes()) == (2,2,48000,2880)
    assert wav.readframes(2881) == expected
assert (output / "audio.wav").stat().st_size == 44 + len(expected)
assert (output / "frame.ppm").read_bytes() == b"P6\n40 30\n255\n" + bytes((17,34,51))*40*30
assert (output / "frame.rgba").read_bytes() == bytes((17,34,51,255))*40*30
assert "clear aa0000" in (output / "canvas.commands").read_text().lower()

PY
for control in null-asset null-surface leak; do
    if bash "$launch" "${mode[@]}" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk 2>"$control.stderr"; then
        echo "Combined negative unexpectedly published output: $control" >&2; exit 1
    fi
    [[ ! -e "$control-out" ]]
    case "$control" in
        null-asset) grep -Fq 'DDB unsupported JNI AssetManager argument: not the current admitted package asset manager' "$control.stderr";;
        null-surface) grep -Fq 'DDB unsupported JNI Surface argument: invalid managed Surface identity or geometry' "$control.stderr";;
        leak) grep -Fq 'DDB authored combined Activity: signed native asset, real Surface, asynchronous PCM' "$control.stderr"
              grep -Fq 'unexpected native fixture message' "$control.stderr";;
    esac
    echo "Combined negative $control: no output"
done
if bash "$launch" --installed-general libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic" \
    "${args[@]}" no-registry normal.signed.apk assets.signed.apk 2>missing-registry.stderr; then exit 1; fi
grep -Eq 'unsupported|requires' missing-registry.stderr
[[ ! -e no-registry && "$before" == "$(sha256sum *.signed.apk)" ]]
mkdir existing-output
printf 'sentinel\n' > existing-output/keep
if bash "$launch" "${mode[@]}" "${args[@]}" existing-output normal.signed.apk assets.signed.apk 2>existing.stderr; then exit 1; fi
[[ $(cat existing-output/keep) == sentinel && $(find existing-output -type f | wc -l) == 1 ]]
if bash "$launch" --ndk-combined-v1 "$stage/ndk" 16777216 --installed-general libexternal_entry.so \
    "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic" "${args[@]}" mismatch normal.signed.apk assets.signed.apk 2>mismatch.stderr; then exit 1; fi
grep -Fq 'Combined mode requires combined registry' mismatch.stderr
[[ ! -e mismatch ]]
echo 'Combined mismatched mode and existing-output controls passed'
echo 'Verified one developer-signed Activity: actual AAsset and Surface scopes, asynchronous native audio, exact RGBA/WAV, rejection without publication.'
