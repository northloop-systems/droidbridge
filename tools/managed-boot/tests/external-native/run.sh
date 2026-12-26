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
mkdir app dex assets
printf '\021\042\063' > assets/color.bin
# Build the DDB runtime and independent developer APK as separate steps.
# No APK/module is built by run-signed-apk.sh itself.
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_native --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$here/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so -o libexternal_entry.so native.o
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
"$sdk/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" -o unsigned.apk
"$sdk/aapt2" link -I "$platform" --manifest "$here/SplitManifest.xml" -A assets -o unsigned-split.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/NativeActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
python3 -I - <<'PY'
from zipfile import ZipFile
with ZipFile("unsigned.apk", "a") as z:
    z.write("dex/classes.dex", "classes.dex")
    z.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalNativeDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for apk in unsigned unsigned-split; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs unsigned.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)
# Optional private authored artifact receipt for independent reviewers; never copy signing key.
if [[ -n ${DDB_EXTERNAL_TEST_RECEIPT_DIR:-} ]]; then
    mkdir -m 700 -- "$DDB_EXTERNAL_TEST_RECEIPT_DIR"
    cp -- unsigned.signed.apk unsigned-split.signed.apk "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"
    chmod 400 "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"*.apk
    printf '%s\n' "$cert" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/cert.sha256"
    printf '%s\n' "$before" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/SHA256SUMS"
fi
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
mode=(--installed-native libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
bash "$launch" "${mode[@]}" "${args[@]}" out unsigned.signed.apk unsigned-split.signed.apk
python3 - <<'PY'
from pathlib import Path
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((16,32,48))*32*24
assert Path("out/classes.txt").read_text().splitlines() == ["dev/ddb/external/NativeActivity$1.class", "dev/ddb/external/NativeActivity.class"]
PY
if bash "$launch" "${args[@]}" refused unsigned.signed.apk unsigned-split.signed.apk 2>refused.err; then exit 1; fi
grep -q 'native admission required' refused.err
[[ ! -e refused && "$before" == "$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)" ]]
echo 'Verified independent developer-signed ARM64 APK through external launcher; actual native scalar results derive frame from signed split asset; managed-only refusal and originals unchanged.'
