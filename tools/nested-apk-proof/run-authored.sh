#!/usr/bin/env bash
# Signed authored split package tests only. All APKs and signing keys are temporary.
set -euo pipefail
umask 077
ulimit -c 0
if [[ $# != 3 ]]; then
    echo "Usage: $0 TRUSTED_DDB_READER SDK_BUILD_TOOLS ANDROID_JAR" >&2
    exit 1
fi
reader=$(realpath -- "$1")
sdk=$(realpath -- "$2")
platform=$(realpath -- "$3")
probe=$(cd -- "$(dirname -- "$0")" && pwd)
pin() { printf '%s  %s\n' "$2" "$1" | sha256sum -c --status -; }
pin "$sdk/aapt2" d1096e11aba9c974644369ee3c50d239acac3f3428ffa928e5b9c14dfb7a57de
pin "$sdk/lib/apksigner.jar" 00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7
pin "$platform" 4566663c3876e022b4fa4ced8c8697c4ab1688267f090114fd92d027b32e619b
if (( $(df -B1 --output=avail "${TMPDIR:-/tmp}" | tail -1) < 2300000000 )); then
    echo 'Insufficient cloud disk reserve for authored setup.' >&2
    exit 1
fi
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
java=$(realpath -- "$(command -v java)")
java_home=$(cd -- "$(dirname -- "$java")/.." && pwd)
for part in base split; do
    attribute=
    if [[ $part == split ]]; then attribute=' split="asset_fixture"'; fi
    cat > "$stage/AndroidManifest-$part.xml" <<XML
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="org.northloop.ddb.nestedassetfixture" $attribute
    android:versionCode="1" android:versionName="1.0">
    <uses-sdk android:minSdkVersion="28" android:targetSdkVersion="35" />
    <application android:hasCode="false" />
</manifest>
XML
    unshare -Urn -- "$sdk/aapt2" link -I "$platform" --manifest "$stage/AndroidManifest-$part.xml" \
        -o "$stage/$part-unsigned.apk"
done
unshare -Urn -- python3 -I - "$stage/split-unsigned.apk" <<'PY'
import random, sys
from zipfile import ZipFile, ZIP_STORED
# Deterministic authored opaque asset, enough to exercise multiple Deflate restarts.
prng = random.Random(615730)
with ZipFile(sys.argv[1], "a") as apk:
    with apk.open("assets/generated.bin", "w") as stream:
        for index in range(40):
            stream.write(index.to_bytes(4, "little") * 512)
            stream.write(prng.randbytes(251 * 1024))
    assert apk.getinfo("assets/generated.bin").compress_type == ZIP_STORED
PY
for signer in A B; do
    unshare -Urn -- timeout 15s "$java_home/bin/keytool" -genkeypair -storetype PKCS12 \
        -keystore "$stage/$signer.p12" -storepass ddb-authored-only -keypass ddb-authored-only \
        -alias fixture -keyalg RSA -keysize 2048 -dname "CN=DDB Nested Asset Fixture $signer" \
        -validity 3650 -noprompt >/dev/null 2>&1
done
sign() {
    unshare -Urn -- timeout 18s "$java" -Xmx160m -XX:ActiveProcessorCount=1 -jar "$sdk/lib/apksigner.jar" sign \
        --ks "$stage/$1.p12" --ks-key-alias fixture --ks-pass pass:ddb-authored-only --key-pass pass:ddb-authored-only \
        --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true \
        --out "$stage/$3.apk" "$stage/$2-unsigned.apk"
}
sign A base base
sign A split asset_fixture
sign B split different_cert
unshare -Urn -- python3 -I - "$stage" <<'PY'
from pathlib import Path
import sys
from zipfile import ZipFile, ZIP_DEFLATED, ZIP_STORED
p = Path(sys.argv[1])
apk = p / "asset_fixture.apk"
raw = bytearray(apk.read_bytes())
with ZipFile(apk) as z:
    item = z.getinfo("assets/generated.bin")
    start = item.header_offset
    name = int.from_bytes(raw[start+26:start+28], "little")
    extra = int.from_bytes(raw[start+28:start+30], "little")
    raw[start+30+name+extra+6149] ^= 1
(p / "integrity_negative.apk").write_bytes(raw)
with ZipFile(p / "authored.apkm", "w") as z:
    z.write(p / "base.apk", "base.apk", compress_type=ZIP_STORED)
    for part in ["asset_fixture", "different_cert", "integrity_negative"]:
        z.write(p / f"{part}.apk", f"{part}.apk", compress_type=ZIP_DEFLATED, compresslevel=1)
PY
hash=$(sha256sum -- "$stage/authored.apkm")
hash=${hash%% *}
check() { bash "$probe/verify-readonly.sh" "$reader" "$sdk/lib/apksigner.jar" "$stage/authored.apkm" "$hash" "$@"; }
expected_asset=$(unshare -Urn -- python3 -I - "$stage/asset_fixture.apk" <<'PY2'
from hashlib import sha256
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1]) as apk:
    m = apk.getinfo("assets/generated.bin")
    with apk.open(m) as source:
        digest = sha256()
        for chunk in iter(lambda: source.read(65536), b""):
            digest.update(chunk)
    print(f"bytes={m.file_size} SHA-256={digest.hexdigest()}")
PY2
)
check --asset-receipt generated.bin base.apk asset_fixture.apk > "$stage/positive"
grep -E 'Member 2: ZIP CRC and APK signature verified,.*checkpoints=[2-9][0-9]* .*expanded_disk_bytes=0' "$stage/positive" >/dev/null
grep -F 'Verified 2 original APK member(s) with one matching signing certificate' "$stage/positive" >/dev/null
grep -F 'Verified APK asset catalog: 1 files, no extracted payloads.' "$stage/positive" >/dev/null
grep -F "Verified asset stream: $expected_asset expanded_disk_bytes=0" "$stage/positive" >/dev/null
set +e
check base.apk integrity_negative.apk > "$stage/integrity-negative.out" 2> "$stage/integrity-negative.err"
integrity=$?
check base.apk different_cert.apk > "$stage/certificate-negative.out" 2> "$stage/certificate-negative.err"
certificate=$?
set -e
[[ $integrity == 3 && $certificate == 4 ]]
grep -F 'Official APK signature verification rejected member 2' "$stage/integrity-negative.err" >/dev/null
grep -F 'Different signing certificates across verified nested APKs' "$stage/certificate-negative.err" >/dev/null
cat "$stage/positive"
printf 'Verified authored split protections: altered signed content refused; individually valid but different split signer refused.\n'
