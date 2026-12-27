#!/usr/bin/env bash
set -euo pipefail
umask 077
sdk=$(realpath "$1"); platform=$(realpath "$2"); converter=$(realpath "$3"); reader=$(realpath "$4"); renderer=$(realpath "$5")
here=$(cd "$(dirname "$0")" && pwd)
launch="$here/../../run-signed-apk.sh"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex assets
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/AndroidManifest.xml" -o base.apk
jar uf base.apk -C dex classes.dex
printf '\000' > assets/refusal.bin
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o positive.apk
printf '\001' > assets/refusal.bin
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o refused.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=WebViewFixtureDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for apk in base positive refused; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs base.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum *.signed.apk)
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert")
bash "$launch" "${args[@]}" out base.signed.apk positive.signed.apk
python3 - <<'PY'
from pathlib import Path
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((23, 40, 57))*32*24
PY
if bash "$launch" "${args[@]}" refused-out base.signed.apk refused.signed.apk 2>refused.err; then
    echo 'WebView HTML rendering was unexpectedly accepted' >&2; exit 1
fi
test ! -e refused-out
grep -Fq 'UnsupportedOperationException: DroidBridge WebView has no content renderer' refused.err
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified signed offline WebViewClient modern and legacy errors, unsupported HTML with no frame, and unchanged packages.'
