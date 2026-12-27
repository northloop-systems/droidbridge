#!/usr/bin/env bash
set -euo pipefail
umask 077
multi=false
if [[ ${1:-} == --multi-frame ]]; then multi=true; shift; fi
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
app_java=("$here/SurfaceActivity.java" "$here/SurfaceRenderer.java" "$here/../normal-load/NativeApplication.java")
mode_flag=--installed-general-surface
if [[ $multi == true ]]; then
    app_source="$here/../external-multiframe"
    app_java=("$app_source/MultiframeActivity.java" "$here/SurfaceRenderer.java" "$here/../normal-load/NativeApplication.java")
    mode_flag=--installed-general-surface-interaction
fi
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex assets
printf '\021\042\063' > assets/color.bin
# Build trusted runtime separately from developer package.
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
bash "$bridge/build-installed-surface.sh" "$rustc" "$lld" "$bionic" "$stage/ndk"
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_surface --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$app_source/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so \
    -rpath '$ORIGIN' -o libexternal_entry.so native.o "$stage/ndk/libandroid.so" "$stage/ndk/libEGL.so" "$stage/ndk/libGLESv3.so" "$bionic/lib64/bionic/libc.so"
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "${app_java[@]}"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalSurfaceDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() {
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"
}
sign assets
for control in normal null foreign stale; do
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
mode=(--ndk-surface-v1 "$stage/ndk" 16777216 "$mode_flag" libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
bash "$launch" "${mode[@]}" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
if [[ $multi == true ]]; then
    grep -Fq 'DDB authored Surface multi-frame lifecycle: same generation resize, new replacement, both retired' launch.stderr
else
    grep -Fq 'DDB authored Surface lifecycle: create, actual present, native scope retired, managed destroy' launch.stderr
fi
python3 - "$multi" <<'PY'
from pathlib import Path
import sys
output = Path("normal-out")
multi = sys.argv[1] == "true"
records = [tuple(map(int, line.split())) for line in (output / "frames.txt").read_text().splitlines()]
if multi:
    assert len(records) == 4
    g = records[0][1]
    next_g = records[3][1]
    assert g > 0 and next_g > g
    assert records == [(1,g,32,24),(2,g,32,24),(3,g,40,30),(4,next_g,24,16)]
    expected = [(17,34,51),(34,51,17),(51,17,34),(16,32,48)]
    activity = "MultiframeActivity"
else:
    assert len(records) == 1
    g = records[0][1]
    assert g > 0 and records[0] == (1,g,40,30)
    expected = [(17,34,51)]
    activity = "SurfaceActivity"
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
    f"dev/ddb/external/{activity}.class", "dev/ddb/external/SurfaceRenderer.class",
])
PY
for control in null foreign stale; do
    if bash "$launch" "${mode[@]}" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk > "$control.stdout" 2> "$control.stderr"; then
        echo "Invalid Surface unexpectedly published frame: $control" >&2; exit 1
    fi
    grep -Fq 'DDB unsupported JNI Surface argument: invalid managed Surface identity or geometry' "$control.stderr"
    [[ ! -e "$control-out" ]]
done
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
if [[ $multi == true ]]; then
    echo 'Verified four actual indexed EGL frames: two 32x24 same-context, same-generation 40x30 resize, new-generation 24x16 replacement; stale/null/unattached refusal and original APKs unchanged.'
else
    echo 'Verified actual independently signed app SurfaceHolder, Bionic ANativeWindow and Mesa EGL40x30 pixel frame, stale native window, managed destroy, invalid/null/retired Surface refusal, original APKs unchanged.'
fi
