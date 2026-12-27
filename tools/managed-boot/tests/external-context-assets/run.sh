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
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir -p app dex assets/fixture
printf '\021\042\063' > assets/fixture/color.bin
printf 'developer signed split marker\n' > assets/fixture/marker.txt
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
bash "$bridge/build-installed-ndk.sh" "$rustc" "$lld" "$bionic" "$stage/ndk"
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_assets --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$here/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so \
    -rpath '$ORIGIN' -o libexternal_entry.so native.o "$stage/ndk/libandroid.so"
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/"*.java "$here/../normal-load/NativeApplication.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalNativeAssetDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() {
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"
}
sign assets
for control in normal null foreign wrong stale foreign-thread null-manager closed-manager retired; do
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
mode=(--ndk-scalar-v1 "$stage/ndk" 16777216 --installed-general-assets libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
bash "$launch" "${mode[@]}" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
python3 - <<'PY'
from pathlib import Path
output = Path("normal-out")
assert (output / "frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((17,34,51))*32*24
PY
grep -Fq '3 completed ARM64 calls' launch.stderr
for control in null foreign wrong stale foreign-thread null-manager closed-manager retired; do
    if bash "$launch" "${mode[@]}" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk 2>"$control.stderr"; then
        echo "Invalid Context unexpectedly published frame: $control" >&2; exit 1
    fi
    [[ ! -e "$control-out" ]]
    if grep -Eq 'null accepted|foreign accepted|wrong accepted|stale accepted|foreign thread accepted|null manager accepted|closed manager accepted|retired Context accepted' "$control.stderr"; then exit 1; fi
    grep -Fq "DDB authored Context negative entry: $control" "$control.stderr"
    case "$control" in
        null) grep -Fq 'DDB Context asset admission refused: null Context' "$control.stderr";;
        foreign|retired|closed-manager) grep -Fq 'DDB Context asset admission refused: not current open managed Context' "$control.stderr";;
        wrong) grep -Fq 'DDB Context.getAssets lookup refused:' "$control.stderr";;
        stale) grep -Fq 'DDB Context.getAssets invocation refused:' "$control.stderr";;
        foreign-thread) grep -Fq 'DDB native call refused:' "$control.stderr";;
        null-manager) grep -Fq 'DDB Context.getAssets returned null or failed' "$control.stderr";;
    esac
    echo "Context refusal $control: exact refusal and no output"
done
if bash "$launch" --ndk-scalar-v1 "$stage/ndk" 16777216 --installed-general libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic" "${args[@]}" no-profile normal.signed.apk assets.signed.apk 2>no-profile.stderr; then exit 1; fi
grep -Fq 'unsupported installed JNI descriptor' no-profile.stderr
[[ ! -e no-profile && "$before" == "$(sha256sum -- *.signed.apk)" ]]
echo 'Verified actual scoped Context.getAssets JNI method and AssetManager split reads; all refusal controls passed.'
