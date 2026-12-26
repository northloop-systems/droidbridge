#!/usr/bin/env bash
# Run parser tests against the actual generated, v2-signed project APK.
set -euo pipefail
umask 077
if [[ $# != 3 ]]; then
    echo "Usage: $0 SDK_BUILD_TOOLS AUTHORED_SYNTHETIC_APK JAVA_HOME" >&2
    exit 1
fi
sdk=$(realpath -- "$1")
apk=$(realpath -- "$2")
java_home=$(realpath -- "$3")
source_dir=$(cd -- "$(dirname -- "$0")/.." && pwd)
case "$(basename -- "$apk")" in synthetic-fixture.apk) ;; *) exit 1 ;; esac
pin() {
    local actual
    actual=$(sha256sum -- "$1")
    [[ ${actual%% *} == "$2" ]]
}
pin "$sdk/aapt2" d1096e11aba9c974644369ee3c50d239acac3f3428ffa928e5b9c14dfb7a57de
pin "$sdk/lib/apksigner.jar" 00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
java() {
    unshare -Urn -- timeout --kill-after=2s 18s "$java_home/bin/java" -XX:ActiveProcessorCount=1 -Xmx96m \
        -Djava.awt.headless=true -Xverify:all "$@"
}
java -jar "$sdk/lib/apksigner.jar" verify --min-sdk-version 24 --verbose --print-certs "$apk" > "$stage/signing"
grep -Fx 'Signer #1 certificate DN: CN=DDB Authored Synthetic Fixture' "$stage/signing" >/dev/null
grep -Fx 'Verified using v2 scheme (APK Signature Scheme v2): true' "$stage/signing" >/dev/null
unshare -Urn -- "$sdk/aapt2" dump xmltree "$apk" --file AndroidManifest.xml > "$stage/manifest"
unshare -Urn -- "$sdk/aapt2" dump resources "$apk" > "$stage/resources"
find "$source_dir/api" "$source_dir/../../runtime/android-threading/src" "$source_dir/../../runtime/android-package-assets/src" -name '*.java' | sort > "$stage/sources"
java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -Xlint:all,-options -Werror -d "$stage/classes" \
    "@$stage/sources" "$source_dir/tests/StartupProfileTest.java" "$source_dir/tests/LocalPackageResourcesTest.java"
java -cp "$stage/classes" ddb.runtime.StartupProfileTest "$stage/manifest" "$stage/resources"
java -cp "$stage/classes" ddb.runtime.LocalPackageResourcesTest "$stage/manifest" "$stage/resources"
