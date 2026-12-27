#!/usr/bin/env bash
set -euo pipefail
umask 077
sdk=$(realpath "$1"); platform=$(realpath "$2"); converter=$(realpath "$3"); reader=$(realpath "$4"); renderer=$(realpath "$5")
here=$(cd "$(dirname "$0")" && pwd)
launch="$here/../../run-signed-apk.sh"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex shadow shadow-dex guard assets native-app native-dex ddb-app ddb-dex hidden
printf '\021\042\063' > assets/color.bin
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/ExternalActivity.java" "$here/SupportColor.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d shadow "$here/FrameworkShadow.java"
jar cf shadow.jar -C shadow .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output shadow-dex shadow.jar
javac -source 8 -target 8 -Xlint:all,-options -Werror -d guard "$here/../../api/ddb/runtime/BundledSupport.java" "$here/BundledSupportTest.java"
javac -source 8 -target 8 -Xlint:all,-options -Werror -d hidden "$here/HiddenClass.java"
jar cf hidden.jar -C hidden .
java -cp guard ddb.runtime.BundledSupportTest input.jar hidden.jar
for pair in 'native SupportNative' 'ddb BridgeShadow'; do
    read -r name source <<< "$pair"
    javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d "$name-app" "$here/$source.java"
    jar cf "$name.jar" -C "$name-app" .
    java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output "$name-dex" "$name.jar"
done
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=SupportFixtureDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for control in normal duplicate shadow native ddb; do
    "$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/AndroidManifest.xml" -o "$control.apk"
    python3 -I - "$control" <<'PY'
import sys
from zipfile import ZipFile
case=sys.argv[1]
with ZipFile(case + ".apk", "a") as archive:
    archive.write(case + "-dex/classes.dex" if case in ("shadow", "native", "ddb") else "dex/classes.dex", "classes.dex")
    if case == "duplicate":
        archive.write("dex/classes.dex", "classes2.dex")
PY
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$control.signed.apk" "$control.apk"
done
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o split.apk
"${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out split.signed.apk split.apk
cert=$("${signer[@]}" verify --print-certs normal.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum *.signed.apk)
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert")
bash "$launch" "${args[@]}" out normal.signed.apk split.signed.apk
python3 - <<'PY'
from pathlib import Path
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((17,34,51))*32*24
assert "android/support/ddbfixture/SupportColor$Value.class" in Path("out/classes.txt").read_text().splitlines()
PY
for control in duplicate shadow native ddb; do
    if bash "$launch" "${args[@]}" "$control-out" "$control.signed.apk" split.signed.apk 2>"$control.err"; then exit 1; fi
    [[ ! -e "$control-out" ]]
    case "$control" in
        duplicate) grep -Fq 'duplicate or excessive DEX classes' "$control.err";;
        shadow) grep -Fq 'reserved runtime class: Landroid/app/FrameworkShadow;' "$control.err";;
        native) grep -Fq 'reserved runtime native declaration: Landroid/support/ddbfixture/SupportNative;' "$control.err";;
        ddb) grep -Fq 'reserved runtime class: Lddb/runtime/BridgeShadow;' "$control.err";;
    esac
done
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified signed bundled support class and nested class frame, duplicate/framework refusal, unchanged packages and parent conflict guard.'
