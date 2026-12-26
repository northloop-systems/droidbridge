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
mkdir app dex dex-second assets
printf '\021\042\063' > assets/color.bin
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/AndroidManifest.xml" -o unsigned.apk
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-apk/SplitManifest.xml" -A assets -o unsigned-split.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/ExternalActivity.java"
jar cf input.jar -C app .
python3 -I "$here/generate.py" input.jar 0 15000
python3 -I "$here/generate.py" second.jar 15000 30050
java -XX:ActiveProcessorCount=2 -Xmx512m -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
java -XX:ActiveProcessorCount=2 -Xmx512m -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex-second second.jar
[[ -f dex/classes.dex && -f dex-second/classes.dex ]]
mv dex-second/classes.dex dex/classes2.dex
python3 -I - <<'PY'
from pathlib import Path
from zipfile import ZipFile
with ZipFile("unsigned.apk", "a") as apk:
    for dex in sorted(Path("dex").glob("classes*.dex")):
        apk.write(dex, dex.name)
PY
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=LargeManagedDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for apk in unsigned unsigned-split; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs unsigned.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" org.northloop.external "$cert")
members=(unsigned.signed.apk unsigned-split.signed.apk)
if bash "$launch" "${args[@]}" default-out "${members[@]}" 2>default.err; then exit 1; fi
grep -Eq 'DEX class table exceeds budget|duplicate or excessive DEX classes' default.err
[[ ! -e default-out ]]
if bash "$launch" --managed-class-budget=30020 "${args[@]}" too-small "${members[@]}" 2>small.err; then exit 1; fi
grep -Eq 'DEX class table exceeds budget|duplicate or excessive DEX classes' small.err
[[ ! -e too-small ]]
if bash "$launch" --managed-class-budget=50001 "${args[@]}" too-large "${members[@]}" 2>large.err; then exit 1; fi
grep -Fq 'Managed class budget must be an integer 20001..50000' large.err
[[ ! -e too-large ]]
if bash "$launch" --managed-class-budget=31000 "${args[@]:0:6}" "$(printf '%064d' 0)" wrong-cert "${members[@]}" 2>cert.err; then exit 1; fi
grep -Fq 'signer does not match' cert.err
[[ ! -e wrong-cert ]]
if bash "$launch" --managed-class-budget=31000 --installed-native libauthored.so "$stage" \
    "$stage" "$stage" "$stage" "$stage" "$stage" "${args[@]}" native-mode "${members[@]}" 2>native-mode.err; then exit 1; fi
grep -Fq 'Larger class budget is managed-only' native-mode.err
[[ ! -e native-mode ]]
python3 -I "$here/verify-work-budget.py" malformed.dex.apk
if unshare -Urn -- timeout --kill-after=2s 30s prlimit --as=536870912 --cpu=20 --fsize=134217728 -- \
    python3 -I "$here/../../inspect-managed-input.py" --class-budget=31000 apk malformed-inventory malformed.dex.apk 2>work.err; then exit 1; fi
grep -Fq 'managed DEX class-data work budget exceeded' work.err
[[ ! -e malformed-inventory ]]
echo 'Managed native-mode incompatibility and malformed repeated class-data work cap passed'
bash "$launch" --managed-class-budget=31000 "${args[@]}" out "${members[@]}" 2>actual.err || { cat actual.err >&2; exit 1; }
cat actual.err >&2
python3 -I - <<'PY'
from pathlib import Path
names = Path("out/classes.txt").read_text().splitlines()
assert len(names) == 30052
assert names == sorted(["org/northloop/external/ExternalActivity$1.class", "org/northloop/external/ExternalActivity.class"]
                       + [f"org/northloop/external/generated/C{i:05d}.class" for i in range(30050)])
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((17,34,51))*32*24
PY
[[ "$before" == "$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)" ]]
echo 'Verified 30,052 authored signed classes, exact converted inventory, actual generated-class load and asset-derived frame; default/undersized/oversized budget and wrong signer refused.'
