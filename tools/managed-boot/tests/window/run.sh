#!/usr/bin/env bash
set -euo pipefail
umask 077
sdk=$(realpath "$1")
platform=$(realpath "$2")
converter=$(realpath "$3")
here=$(cd "$(dirname "$0")" && pwd)
root=$(realpath "$here/../../../..")
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex
find "$root/tools/managed-boot/api" "$root/runtime/android-threading/src" \
    "$root/runtime/android-package-assets/src" -name '*.java' | sort >sources
javac -source 8 -target 8 -Xlint:all,-options -Werror -d compat @sources "$here/WindowBoot.java"
jar cf compat.jar -C compat .
"$sdk/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" -o unsigned.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/WindowActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
jar uf unsigned.apk -C dex classes.dex
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=DDB -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
"${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --out signed.apk unsigned.apk
"${signer[@]}" verify --verbose signed.apk
"$sdk/aapt2" dump xmltree signed.apk --file AndroidManifest.xml >manifest
"$sdk/aapt2" dump resources signed.apk >resources
java -jar "$converter" signed.apk guest.jar --classpath compat.jar --threads 1
unshare -Urn -- timeout 15s java -Djava.awt.headless=true -Xverify:all -Dddb.dataRoot="$stage/data" \
    -cp compat.jar:guest.jar ddb.runtime.WindowBoot manifest resources | tee result
grep -Fxq "Verified window callbacks C32x2416x1232x24RC32x2440x30D" result
