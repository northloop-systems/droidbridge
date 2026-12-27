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
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
common=(--edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2)
"$rustc" "${common[@]}" --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" "${common[@]}" --crate-name external_ref --crate-type lib --emit=obj \
    --extern ddb_fixture_jni=libdeveloperjni.rlib "$here/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so \
    -rpath '$ORIGIN' -o libexternal_entry.so native.o "$bionic/lib64/bionic/libc.so"
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app \
    "$here/ArrayActivity.java" "$here/../normal-load/NativeApplication.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalObjectArrayDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() {
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"
}
sign assets
for control in normal subclass covariant oversized bounds exhaust negative-index element-handle null-handle deleted-array deleted stale foreign-thread; do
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
mode=(--installed-general libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
bash "$launch" "${mode[@]}" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
grep -Fq '6 completed ARM64 calls' launch.stderr
python3 - <<'PYTEST'
from pathlib import Path
assert Path("normal-out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((16,32,48))*32*24
PYTEST
for control in subclass covariant oversized bounds exhaust negative-index element-handle null-handle deleted-array deleted stale foreign-thread; do
    if bash "$launch" "${mode[@]}" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk 2>"$control.stderr"; then
        echo "Rejected reference case unexpectedly ran: $control" >&2; exit 1
    fi
    [[ ! -e "$control-out" ]]
    grep -Fq "DDB authored object array refusal entered: $control" "$control.stderr"
    case "$control" in
        subclass|covariant|oversized) grep -Fq 'DDB unsupported JNI object array: exact type, element identity or length refused' "$control.stderr";;
        bounds|exhaust|negative-index|element-handle|null-handle|deleted-array) grep -Fq "DDB JNI object array access refused: bounds, handle or local budget" "$control.stderr";;
        stale|deleted) grep -Fq "DDB JNI object array local identity refused: stale or deleted reference" "$control.stderr";;
        foreign-thread) grep -Fq "DDB JNI object array call refused: foreign owner thread" "$control.stderr";;
    esac
    echo "Reference negative $control: no output"
done
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified signed bounded read-only typed object arrays, actual null/alias/class identity and non-reused element handles.'
