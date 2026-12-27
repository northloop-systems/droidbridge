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
app_source="$here"
app_java=("$here/CombinedCallbackActivity.java" "$here/../external-combined-persistent/CombinedPersistentActivity.java" "$here/../external-java-callbacks/CallbackBridge.java" "$here/../external-persistent-surface/PersistentRenderer.java" "$here/../external-service-signatures/NativeAssets.java" "$here/../external-audio/AudioBridge.java" "$here/../normal-load/NativeApplication.java")
repo=$(realpath "$here/../../../..")
mode_flag=--installed-general-combined-persistent-callbacks-interaction
stage=$(mktemp -d)
trap 'status=$?; if (( status != 0 )); then echo "Signed callback fixture failed at line $LINENO (control=${control:-unset})" >&2; for f in "${control:-unset}.stderr" no-callback-mode.stderr mismatch.stderr existing.stderr; do if [[ -f "$f" ]]; then cat "$f" >&2; fi; done; fi; rm -rf -- "$stage"; exit "$status"' EXIT
cd "$stage"
mkdir -p app dex assets/fixture
printf '\021\042\063' > assets/fixture/color.bin
printf "developer signed split marker\n" > assets/fixture/marker.txt
# Build trusted runtime separately from developer package.
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
bash "$bridge/build-installed-surface.sh" "$rustc" "$lld" "$bionic" "$stage/ndk" --combined
common=(--edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2)
"$rustc" "${common[@]}" --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
{ printf '#![no_std]\n'; cat "$repo/compat/opensles/src/abi.rs"; } > sl_abi.rs
"$rustc" "${common[@]}" --crate-name ddb_sl_abi --crate-type rlib sl_abi.rs -o libdeveloper_sl.rlib
for kind in assets surface audio callbacks; do
    case "$kind" in
        assets) source="$here/../external-combined-persistent/assets.rs" ;;
        surface) source="$here/../external-persistent-surface/native.rs" ;;
        audio) source="$here/../external-audio/native.rs" ;;
        callbacks) source="$here/../external-java-callbacks/native.rs" ;;
    esac
    sed "s/fn JNI_OnLoad(/fn ddb_register_$kind(/" "$source" > "$kind.rs"
    "$rustc" "${common[@]}" --crate-name "external_$kind" --crate-type lib --emit=obj \
        --extern ddb_fixture_jni=libdeveloperjni.rlib --extern ddb_sl_abi=libdeveloper_sl.rlib "$kind.rs" -o "$kind.o"
done
"$rustc" "${common[@]}" --crate-name external_combined_persistent --crate-type lib --emit=obj \
    --extern ddb_fixture_jni=libdeveloperjni.rlib "$here/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so \
    -rpath '$ORIGIN' -o libexternal_entry.so native.o assets.o surface.o audio.o callbacks.o \
    "$stage/ndk/libandroid.so" "$stage/ndk/libEGL.so" "$stage/ndk/libGLESv3.so" "$stage/ndk/libOpenSLES.so" "$bionic/lib64/bionic/libc.so"
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "${app_java[@]}"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalCombinedPersistentDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() {
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"
}
sign assets
for control in normal null foreign stale resize-live replace-live leak asset-closed asset-null audio-leak callback-unknown callback-static callback-descriptor callback-stale-class callback-stale-method callback-exception callback-reenter callback-private callback-inherited callback-wrong-receiver; do
    sed "s/android:value=\"normal\"/android:value=\"$control\"/" "$app_source/AndroidManifest.xml" > "$control.xml"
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
mode=(--ndk-combined-v1 "$stage/ndk" 16777216 "$mode_flag" libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
bash "$launch" "${mode[@]}" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
grep -Fq "DDB authored live services app callback verified" launch.stderr
grep -Fq 'DDB authored combined persistent Surface, AAsset and asynchronous PCM: explicit scoped retirement' launch.stderr
python3 - <<'PY2'
from pathlib import Path
import struct, wave
output = Path("normal-out")
expected_samples = b"".join(struct.pack("<hh", (((i*31+k*17+17)%257)-128)*7,
    (((i*13+k*23+17)%251)-125)*5) for k in range(1,7) for i in range(480))
with wave.open(str(output / "audio.wav"), "rb") as wav:
    assert (wav.getnchannels(),wav.getsampwidth(),wav.getframerate(),wav.getnframes()) == (2,2,48000,2880)
    assert wav.readframes(2881) == expected_samples
assert (output / "audio.wav").stat().st_size == 44 + len(expected_samples)
records = [tuple(map(int, line.split())) for line in (output / "frames.txt").read_text().splitlines()]
assert len(records) == 4
g = records[0][1]
next_g = records[3][1]
assert g > 0 and next_g > g
assert records == [(1,g,32,24),(2,g,32,24),(3,g,40,30),(4,next_g,24,16)]
expected = [(17,34,51),(34,51,17),(51,17,34),(16,32,48)]
activity = "CombinedPersistentActivity"
for (index,generation,width,height), rgb in zip(records, expected):
    assert (output / f"frame-{index}.rgba").read_bytes() == bytes((*rgb,255))*width*height
    assert (output / f"frame-{index}.ppm").read_bytes() == f"P6\n{width} {height}\n255\n".encode() + bytes(rgb)*width*height
index,generation,width,height = records[-1]
assert tuple(map(int, (output / "surface.txt").read_text().split())) == (generation,width,height)
assert (output / "frame.rgba").read_bytes() == (output / f"frame-{index}.rgba").read_bytes()
assert (output / "frame.ppm").read_bytes() == (output / f"frame-{index}.ppm").read_bytes()
assert "clear aa0000" in (output / "canvas.commands").read_text().lower()
assert (output / "classes.txt").read_text().splitlines() == sorted([
    "dev/ddb/external/NativeApplication.class", f"dev/ddb/external/{activity}$1.class",
    f"dev/ddb/external/{activity}.class", "dev/ddb/external/CombinedCallbackActivity.class", "dev/ddb/external/CallbackBridge.class", "dev/ddb/external/PersistentRenderer.class", "dev/ddb/external/NativeAssets.class", "dev/ddb/external/AudioBridge.class",
])
PY2
for control in null foreign stale resize-live replace-live leak asset-closed asset-null audio-leak callback-unknown callback-static callback-descriptor callback-stale-class callback-stale-method callback-exception callback-reenter callback-private callback-inherited callback-wrong-receiver; do
    echo "Checking signed refusal: $control" >&2
    if bash "$launch" "${mode[@]}" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk > "$control.stdout" 2> "$control.stderr"; then
        echo "Invalid Surface unexpectedly published frame: $control" >&2; exit 1
    fi
    case "$control" in
        callback-unknown|callback-static|callback-private|callback-inherited) grep -Fq "DDB JNI callback declaration refused: not a public ordinary declared app method" "$control.stderr" ;;
        callback-descriptor|callback-stale-class) grep -Fq "DDB JNI callback lookup refused: unadmitted class, method signature or scope" "$control.stderr" ;;
        callback-stale-method|callback-wrong-receiver) grep -Fq "DDB JNI callback invocation refused: stale method, receiver, return kind or scope" "$control.stderr" ;;
        callback-exception) grep -Fq "DDB JNI callback Java exception: session refused" "$control.stderr" ;;
        callback-reenter) grep -Fq "DDB native call refused: scoped JNI argument, receiver, or guest execution failed" "$control.stderr" ;;
        null|foreign|stale) grep -Fq 'DDB unsupported JNI Surface argument: invalid managed Surface identity or geometry' "$control.stderr" ;;
        resize-live|replace-live) grep -Fq 'persistent Surface geometry or generation changed before explicit retirement' "$control.stderr" ;;
        asset-closed|asset-null) grep -Fq 'DDB unsupported JNI AssetManager argument: not the current admitted package asset manager' "$control.stderr" ;;
        audio-leak) grep -Fq "DDB authored live services app callback verified" "$control.stderr"
                    grep -Fq 'DDB authored combined persistent Surface, AAsset and asynchronous PCM: explicit scoped retirement' "$control.stderr"
                    grep -Fq 'unexpected native fixture message' "$control.stderr" ;;
        leak) grep -Fq 'persistent Surface retained at session termination' "$control.stderr" ;;
    esac
    if [[ $control == callback-* ]]; then
        grep -Fq "32x24 actual Mesa and ANativeWindow post match" "$control.stderr"
        ! grep -Fq "unsupported callback accepted" "$control.stderr"
    fi
    [[ ! -e "$control-out" ]]
done
if bash "$launch" --ndk-combined-v1 "$stage/ndk" 16777216 --installed-general-surface-persistent-interaction libexternal_entry.so \
    "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic" "${args[@]}" mismatch normal.signed.apk assets.signed.apk 2>mismatch.stderr; then exit 1; fi
grep -Fq 'Combined mode requires combined registry' mismatch.stderr
[[ ! -e mismatch ]]
mkdir existing-output
printf 'sentinel\n' > existing-output/keep
if bash "$launch" "${mode[@]}" "${args[@]}" existing-output normal.signed.apk assets.signed.apk 2>existing.stderr; then exit 1; fi
[[ $(cat existing-output/keep) == sentinel && $(find existing-output -type f | wc -l) == 1 ]]
plain_mode=("${mode[@]}")
plain_mode[3]=--installed-general-combined-persistent-interaction
if bash "$launch" "${plain_mode[@]}" "${args[@]}" no-callback-mode normal.signed.apk assets.signed.apk 2>no-callback-mode.stderr; then exit 1; fi
grep -Fq "32x24 actual Mesa and ANativeWindow post match" no-callback-mode.stderr
grep -Fq "DDB authored callback state mismatch: expected=1122868 actual=-99 state=0" no-callback-mode.stderr
[[ ! -e no-callback-mode ]]
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified independently signed actual Java owner callbacks, persistent Surface, authenticated native AAsset scopes and asynchronous OpenSL across distinct callbacks, four exact frames and PCM, refusal without any joint publication.'
