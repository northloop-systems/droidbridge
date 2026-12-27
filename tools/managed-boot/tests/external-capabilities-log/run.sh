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
printf 'developer cap log fixture\n' > assets/marker
javac -source 8 -target 8 -Xlint:all,-options,-deprecation -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 29 --output dex input.jar
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o assets.apk
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=CapabilitiesLogFixtureDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
sign() { "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$1.signed.apk" "$1.apk"; }
sign assets
for control in normal priority null-message; do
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
grep -Fq 'DDB authored capabilities and local diagnostic bounds verified' normal.stderr
python3 - <<'PY'
from pathlib import Path
assert Path("normal-out/frame.ppm").read_bytes()==b"P6\n32 24\n255\n"+bytes((17,34,51))*32*24
PY
grep -Fxq 'DDB app log I [Fixture] info witness' normal.stderr
grep -Fxq 'DDB app log W [Fixture] warn\nline\r\t\u001b' normal.stderr
grep -Fxq 'DDB app log E [Fixture] error witness [exception details omitted]' normal.stderr
grep -Fxq 'DDB app log A [Fixture] assert witness' normal.stderr
[[ $(grep -Fc 'DDB app log I [Budget] counted' normal.stderr) == 124 ]]
[[ $(grep -c '^DDB app log ' normal.stderr) == 128 ]]
if grep -Eq 'FILTERED_|OMITTED_THROWABLE_SENTINEL|OVERLONG_TAG_SENTINEL|OVER_BUDGET_SENTINEL' normal.stderr; then exit 1; fi
for control in priority null-message; do
    if bash "$launch" "${args[@]}" "$control-out" "$control.signed.apk" assets.signed.apk 2>"$control.stderr"; then exit 1; fi
    grep -Fq "authored capability/log mode $control" "$control.stderr"
    [[ ! -e "$control-out" ]]
done
grep -Fq 'unknown log priority' priority.stderr
grep -Fq 'log message' null-message.stderr
if grep -Fq 'INVALID_PRIORITY_SENTINEL' priority.stderr; then exit 1; fi
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified signed software capability profile and bounded local logging, exact diagnostics and refusal controls.'
