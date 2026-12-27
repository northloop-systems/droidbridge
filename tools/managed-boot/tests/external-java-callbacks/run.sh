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
app_java=("$here/CallbackActivity.java" "$here/CallbackBridge.java" "$here/../normal-load/NativeApplication.java")
mode_flag=--installed-general-callbacks
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex assets
printf '\021\042\063' > assets/color.bin
# Build trusted runtime separately from developer package.
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_surface --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$app_source/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so \
    -o libexternal_entry.so native.o
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "${app_java[@]}"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalCallbackDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() {
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"
}
sign assets
for control in normal unknown static wrong-descriptor stale-class stale-method exception reenter private inherited wrong-receiver; do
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
mode=("$mode_flag" libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
bash "$launch" "${mode[@]}" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
python3 -I - <<'PY2'
from pathlib import Path
out=Path("normal-out")
assert (out/"frame.ppm").read_bytes()==b"P6\n32 24\n255\n"+bytes((17,34,52))*32*24
assert (out/"classes.txt").read_text().splitlines()==sorted(["dev/ddb/external/NativeApplication.class","dev/ddb/external/CallbackActivity$1.class","dev/ddb/external/CallbackActivity.class","dev/ddb/external/CallbackBridge.class"])
PY2
for control in unknown static wrong-descriptor stale-class stale-method exception reenter private inherited wrong-receiver; do
    if bash "$launch" "${mode[@]}" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk > "$control.stdout" 2> "$control.stderr"; then
        echo "Invalid Surface unexpectedly published frame: $control" >&2; exit 1
    fi
    ! grep -Fq 'unsupported callback accepted' "$control.stderr"
    case "$control" in
        unknown|static|private|inherited) grep -Fq 'DDB JNI callback declaration refused: not a public ordinary declared app method' "$control.stderr" ;;
        wrong-descriptor|stale-class) grep -Fq 'DDB JNI callback lookup refused: unadmitted class, method signature or scope' "$control.stderr" ;;
        stale-method|wrong-receiver) grep -Fq 'DDB JNI callback invocation refused: stale method, receiver, return kind or scope' "$control.stderr" ;;
        exception) grep -Fq 'DDB JNI callback Java exception: session refused' "$control.stderr" ;;
        reenter) grep -Fq 'DDB native call refused: scoped JNI argument, receiver, or guest execution failed' "$control.stderr" ;;
    esac
    [[ ! -e "$control-out" ]]
done
if bash "$launch" --installed-general "${mode[@]:1}" "${args[@]}" default-refused normal.signed.apk assets.signed.apk 2>default.err; then exit 1; fi
[[ ! -e default-refused ]]
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified separately signed exact Java receiver callbacks from actual ARM64 JNI, signed extrema/asset-derived pixels and unsupported callback controls.'
