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
printf '\021\042\063' > assets/color.bin
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 29 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/AndroidManifest.xml" -o base.apk
jar uf base.apk -C dex classes.dex
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o split.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=TraceFixtureDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for apk in base split; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs base.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum *.signed.apk)
for run in first second; do
    bash "$launch" "$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert" "$run" base.signed.apk split.signed.apk
    python3 - "$run" <<'PY'
from pathlib import Path
import sys
assert Path(sys.argv[1], "frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((17,34,51))*32*24
PY
done
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified two signed application launches with disabled public Trace API, nested and cross-thread sections, counters and disabled argument behavior.'
