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
printf 'developer fragment fixture\n' > assets/marker
javac -source 8 -target 8 -Xlint:all,-options,-deprecation -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 29 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=FragmentFixtureDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() { "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"; }
sign assets
for control in normal error destroy-error duplicate visual; do
    sed "s/android:value=\"normal\"/android:value=\"$control\"/" "$here/AndroidManifest.xml" > "$control.xml"
    "$sdk/aapt2" link -I "$platform" --manifest "$control.xml" -o "$control.apk"
    python3 -I - "$control.apk" <<'PY'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as apk: apk.write("dex/classes.dex", "classes.dex")
PY
    sign "$control"
done
cert=$("${signer[@]}" verify --print-certs normal.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum *.signed.apk)
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert")
bash "$launch" "${args[@]}" normal-out normal.signed.apk assets.signed.apk 2>normal.stderr || { cat normal.stderr >&2; exit 1; }
cat normal.stderr >&2
grep -Fq 'DDB authored Fragment verified actual Lifecycle and ordered transactions' normal.stderr
python3 - <<'PY'
from pathlib import Path
assert Path("normal-out/frame.ppm").read_bytes()==b"P6\n32 24\n255\n"+bytes((17,34,51))*32*24
PY
if bash "$launch" "${args[@]}" error-out error.signed.apk assets.signed.apk 2>error.stderr; then exit 1; fi
grep -Fq 'authored fragment callback failure' error.stderr
[[ ! -e error-out ]]
if bash "$launch" "${args[@]}" destroy-out destroy-error.signed.apk assets.signed.apk 2>destroy.stderr; then exit 1; fi
grep -Fq 'authored fragment late callback failure' destroy.stderr
[[ ! -e destroy-out ]]
for control in duplicate visual; do
    if bash "$launch" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk 2>"$control.stderr"; then exit 1; fi
    [[ ! -e "$control-out" ]]
done
grep -Fq 'Fragment already added or manager limit' duplicate.stderr
grep -Fq 'visual Fragment views unsupported' visual.stderr
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified signed actual Fragment lifecycle and controls; rejected duplicate, visual and callback-failed output.'
