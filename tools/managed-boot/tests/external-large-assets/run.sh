#!/usr/bin/env bash
set -euo pipefail
umask 077
[[ $# == 11 ]]
sdk=$(realpath "$1"); platform=$(realpath "$2"); converter=$(realpath "$3")
reader=$(realpath "$4"); renderer=$(realpath "$5"); qemu=$(realpath "$6")
cross=$(realpath "$7"); llvm=$(realpath "$8"); lld=$(realpath "$9")
rustc=$(realpath "${10}"); bionic=$(realpath "${11}")
here=$(cd "$(dirname "$0")" && pwd)
prior="$here/../external-native"; launcher="$here/../../run-signed-apk.sh"
bridge="$here/../../../live-jni-bridge"
base_root=${DDB_LARGE_TEST_ROOT:-$HOME/.test}
stage=$(mktemp -d -- "$base_root/ddb-large-assets.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex assets
# Generated, developer-authored data only. Keep the two individual asset
# lengths under the unchanged 128 MiB/file service cap.
python3 -I - <<'PY'
from pathlib import Path
from shutil import disk_usage
assert disk_usage(".").free >= 4 * 1024**3
for name, offset in (("large-a.bin", 17), ("large-b.bin", 93)):
    chunk = bytes((i + offset) % 256 for i in range(256)) * 4096
    with open(Path("assets") / name, "xb") as out:
        for _ in range(70):
            out.write(chunk)
Path("assets/color.bin").write_bytes(bytes((17,34,51)))
PY
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_native --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$prior/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so -o libexternal_entry.so native.o
"$sdk/aapt2" link -I "$platform" --manifest "$prior/AndroidManifest.xml" -o base.apk
"$sdk/aapt2" link -I "$platform" --manifest "$prior/SplitManifest.xml" -o split.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/NativeActivity.java"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
python3 -I - <<'PY'
from pathlib import Path
from zipfile import ZipFile, ZIP_STORED
from shutil import copyfile
with ZipFile("base.apk", "a") as z:
    z.write("dex/classes.dex", "classes.dex")
    z.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
with ZipFile("split.apk", "a", compression=ZIP_STORED, allowZip64=False) as z:
    for p in Path("assets").iterdir():
        z.write(p, str(p))
assert Path("split.apk").stat().st_size > 128 * 1024**2
copyfile("split.apk", "mixed.apk")
copyfile("split.apk", "alias.apk")
with ZipFile("alias.apk", "a", compression=ZIP_STORED, allowZip64=False) as z:
    z.writestr("assets/../escaped.bin", b"authored invalid member path")
with ZipFile("mixed.apk", "a", compression=ZIP_STORED, allowZip64=False) as z:
    z.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY
rm -rf assets
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=LargeAssetDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for pkg in base split mixed alias; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$pkg.signed.apk" "$pkg.apk"
done
"$sdk/aapt2" link -I "$platform" --manifest "$prior/SplitManifest.xml" -o tiny.apk
keytool -genkeypair -keystore other.p12 -storepass fixture -alias test -keyalg RSA -dname CN=OtherDeveloper -validity 2
"${signer[@]}" sign --ks other.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false     --v2-signing-enabled true --v3-signing-enabled true --out tiny-other.signed.apk tiny.apk
rm -f base.apk split.apk mixed.apk alias.apk tiny.apk test.p12 other.p12
cert=$("${signer[@]}" verify --print-certs base.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum *.signed.apk)
if [[ -n ${DDB_EXTERNAL_TEST_RECEIPT_DIR:-} ]]; then
    mkdir -m 700 "$DDB_EXTERNAL_TEST_RECEIPT_DIR"
    cp *.signed.apk "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"
    chmod 400 "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"*.apk
    printf '%s\n' "$cert" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/cert.sha256"
    printf '%s\n' "$before" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/SHA256SUMS"
fi
mode=(--installed-native libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
budget=--asset-split-budget=167772160
/usr/bin/time -v bash "$launcher" "$budget" "${mode[@]}" "${args[@]}" good-out base.signed.apk split.signed.apk > good.stdout 2>good.stderr || { cat good.stderr >&2; exit 1; }
cat good.stderr >&2
grep -Fq 'DDB verified asset-only split:' good.stderr
grep -Fq 'native-staged-bytes=0' good.stderr
grep -Fq 'verified all 146800640 streamed bytes and native result' good.stderr
python3 -I - <<'PY'
from pathlib import Path
p=Path("good-out/frame.ppm").read_bytes()
header = b"P6\n32 24\n255\n"
assert p == header + bytes((16,32,48))*32*24, p[:40]
PY
reject() {
    local name=$1 reason=$2
    shift 2
    if bash "$launcher" "$@" "${mode[@]}" "${args[@]}" "$name-out" base.signed.apk "${SPLIT:-split.signed.apk}" > "$name.stdout" 2> "$name.stderr"; then
        echo "Unexpected signed large asset control success: $name" >&2; exit 1
    fi
    grep -Fq "$reason" "$name.stderr"
    [[ ! -e "$name-out" ]]
}
reject default 'bounded regular APK source'
reject too-small 'member raw size exceeds snapshot budget' --asset-split-budget=136314880
SPLIT=alias.signed.apk reject alias 'only explicit asset-only splits may exceed the bound' "$budget"
SPLIT=tiny-other.signed.apk reject signer 'APK signer does not match expected certificate' "$budget"
SPLIT=mixed.signed.apk reject mixed 'only explicit asset-only splits may exceed the bound' "$budget"
if bash "$launcher" "$budget" "${mode[@]}" "${args[@]}" large-base-out split.signed.apk base.signed.apk >large-base.stdout 2>large-base.stderr; then
    echo 'Large split was accepted as base' >&2; exit 1
fi
grep -Fq 'member raw size exceeds snapshot budget' large-base.stderr
[[ ! -e large-base-out ]]
# Direct stager independently enforces the same exact signed role; bypass only
# the preflight in this test with a separately generated, signed mixed member.
mkdir -m 700 mixed-stage mixed-bundle stager
javac -Xlint:all -Werror -cp "$sdk/lib/apksigner.jar" -d stager "$here/../../../nested-apk-proof/src/"{StageInstalledNative,VerifyNestedApk,InstallIdentity}.java
python3 -I - <<'PY'
from zipfile import ZipFile, ZIP_STORED
from pathlib import Path
with ZipFile("mixed-bundle/selected.apkm", "x", compression=ZIP_STORED, allowZip64=False) as z:
    z.write("base.signed.apk", "base.apk")
    z.write("mixed.signed.apk", "split.apk")
Path("mixed-bundle/selected.apkm").chmod(0o400)
PY
if java -Xmx128m -cp "stager:$sdk/lib/apksigner.jar" StageInstalledNative "$budget" "$reader" "$stage/mixed-bundle/selected.apkm" dev.ddb.external "$cert" libexternal_entry.so "$stage/mixed-stage" base.apk split.apk > stage.stdout 2>stage.stderr; then
    echo 'Mixed verified member entered native stage' >&2; exit 1
fi
grep -Fq 'installed native APK snapshot exceeds staging bound' stage.stderr
[[ -z $(find mixed-stage -mindepth 1 -print -quit) ]]
[[ "$before" == "$(sha256sum *.signed.apk)" ]]
echo 'Verified 140 MiB stored signed asset-only split byte-for-byte through actual managed+ARM64 launch, native copy avoided; default/undersized/aliased/mixed/wrong-signer/large-base and direct stager refused; originals unchanged.'
