#!/usr/bin/env bash
set -euo pipefail
umask 077
sdk=$(realpath "$1")
platform=$(realpath "$2")
converter=$(realpath "$3")
reader=$(realpath "$4")
renderer=$(realpath "$5")
here=$(cd "$(dirname "$0")" && pwd)
launch="$here/../../run-signed-apk.sh"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex assets
printf '\021\042\063' > assets/color.bin
"$sdk/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" -o unsigned.apk
"$sdk/aapt2" link -I "$platform" --manifest "$here/SplitManifest.xml" -A assets -o unsigned-split.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
jar uf unsigned.apk -C dex classes.dex
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for apk in unsigned unsigned-split; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs unsigned.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)
bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert" out unsigned.signed.apk unsigned-split.signed.apk
python3 - <<'PY'
from pathlib import Path
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((17,34,51))*32*24
assert Path("out/classes.txt").read_text().splitlines() == ["org/northloop/external/ExternalActivity$1.class", "org/northloop/external/ExternalActivity.class"]
PY
if bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$(printf '%064d' 0)" bad unsigned.signed.apk 2>bad.err; then exit 1; fi
grep -q 'signer does not match' bad.err
[[ ! -e bad ]]
keytool -genkeypair -keystore other.p12 -storepass fixture -alias other -keyalg RSA -dname CN=OtherDeveloper -validity 2
"${signer[@]}" sign --ks other.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out other-split.apk unsigned-split.apk
if bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert" wrong-split unsigned.signed.apk other-split.apk 2>wrong-split.err; then exit 1; fi
grep -q 'signer does not match' wrong-split.err
[[ ! -e wrong-split ]]
ln -s unsigned.signed.apk symlink.apk
if bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert" link-out symlink.apk 2>link.err; then exit 1; fi
grep -q 'DDB launch files:' link.err
[[ ! -e link-out ]]
# A caller-owned output must never be replaced, even if empty.
mkdir committed
if python3 -I "$here/../../launch-files.py" publish out committed 2>existing.err; then exit 1; fi
[[ -d committed && -z $(find committed -mindepth 1 -print -quit) ]]

if bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert" missing unsigned.signed.apk 2>missing.err; then exit 1; fi
grep -q 'required split asset not available' missing.err
[[ ! -e missing && "$before" == "$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)" ]]
# An APK may contain a native declaration even without an ELF entry. Refuse it
# before translation or Activity execution, with the actual DEX method descriptor.
mkdir native-app native-dex
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d native-app "$here/NativeDeclaration.java"
jar cf native-input.jar -C native-app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output native-dex native-input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" -o native.apk
jar uf native.apk -C native-dex classes.dex
"${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out native.signed.apk native.apk
if bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert" native-out native.signed.apk 2>native.err; then exit 1; fi
grep -Fq 'Lorg/northloop/external/NativeDeclaration;->requiresNative(Ljava/lang/String;)I; native admission required' native.err
[[ ! -e native-out ]]
echo 'Verified separately built signed external APK launch, split asset frame, wrong signer and missing split refusal; source APKs unchanged.'
