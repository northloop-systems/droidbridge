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
printf 'developer intent fixture\n' > assets/marker
javac -source 8 -target 8 -Xlint:all,-options,-deprecation -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 29 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=IntentResourceFixtureDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() { "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"; }
sign assets
"$sdk/aapt2" compile --dir "$here/res" -o compiled.zip
for control in normal unknown wrong-type qualifier malformed-uri; do
    sed "s/android:value=\"normal\"/android:value=\"$control\"/" "$here/AndroidManifest.xml" > "$control.xml"
    "$sdk/aapt2" link -I "$platform" --manifest "$control.xml" -o "$control.apk" compiled.zip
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
grep -Fq 'DDB authored Intent data/extras and resource colors verified' normal.stderr
python3 - <<'PY'
from pathlib import Path
assert Path("normal-out/frame.ppm").read_bytes()==b"P6\n32 24\n255\n"+bytes((17,34,51))*32*24
PY
for control in unknown wrong-type qualifier malformed-uri; do
    if bash "$launch" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk 2>"$control.stderr"; then exit 1; fi
    grep -Fq "authored intent/color mode $control" "$control.stderr"
    [[ ! -e "$control-out" ]]
done
grep -Fq 'unknown resource 0x0' unknown.stderr
grep -Fq 'no supported default color' wrong-type.stderr
grep -Fq 'no supported default color' qualifier.stderr
grep -Fq 'Malformed escape pair' malformed-uri.stderr
if bash "$launch" "${args[@]}" unsigned-out normal.apk assets.signed.apk 2>unsigned.stderr; then exit 1; fi
[[ ! -e unsigned-out ]]
grep -Fq 'DOES NOT VERIFY' unsigned.stderr
if grep -Fq 'authored intent/color mode' unsigned.stderr; then exit 1; fi
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified signed Intent values and actual resource colors; unknown, wrong-type, qualifier-only, malformed URI and unsigned controls refused.'
