#!/usr/bin/env bash
set -euo pipefail
umask 077
sdk=$(realpath "$1")
platform=$(realpath "$2")
converter=$(realpath "$3")
reader=$(realpath "$4")
renderer=$(realpath "$5")
qemu=$(realpath "$6")
cross=$(realpath "$7")
llvm=$(realpath "$8")
lld=$(realpath "$9")
rustc=$(realpath "${10}")
bionic=$(realpath "${11}")
here=$(cd "$(dirname "$0")" && pwd)
launch="$here/../../run-signed-apk.sh"
bridge="$here/../../../live-jni-bridge"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex dex-second assets blocked-app blocked-dex
printf '\021\042\063' > assets/color.bin
"$sdk/aapt2" link -I "$platform" --manifest "$here/../normal-load/AndroidManifest.xml" -o unsigned.apk
"$sdk/aapt2" link -I "$platform" --manifest "$here/../external-native/SplitManifest.xml" -A assets -o unsigned-split.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "$here/NativeActivity.java" "$here/../normal-load/NativeApplication.java"
jar cf input.jar -C app .
python3 -I "$here/../external-large/generate.py" input.jar 0 15000
python3 -I "$here/../external-large/generate.py" second.jar 15000 30050
java -XX:ActiveProcessorCount=2 -Xmx512m -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
java -XX:ActiveProcessorCount=2 -Xmx512m -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex-second second.jar
[[ -f dex/classes.dex && -f dex-second/classes.dex ]]
mv dex-second/classes.dex dex/classes2.dex
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_native --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$here/../external-native/native.rs" -o native.o
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so -o libexternal_entry.so native.o
python3 -I - <<'PY'
from pathlib import Path
from zipfile import ZipFile
with ZipFile("unsigned.apk", "a") as apk:
    for dex in sorted(Path("dex").glob("classes*.dex")):
        apk.write(dex, dex.name)
    apk.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=LargeNativeDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
for apk in unsigned unsigned-split; do
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false \
        --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs unsigned.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
members=(unsigned.signed.apk unsigned-split.signed.apk)
mode=(--installed-general libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
if bash "$launch" "${mode[@]}" "${args[@]}" default-out "${members[@]}" 2>default.err; then exit 1; fi
grep -Eq 'DEX class table exceeds budget|duplicate or excessive DEX classes' default.err
[[ ! -e default-out ]]
if bash "$launch" --native-class-budget=30020 "${mode[@]}" "${args[@]}" too-small "${members[@]}" 2>small.err; then exit 1; fi
grep -Eq 'DEX class table exceeds budget|duplicate or excessive DEX classes' small.err
[[ ! -e too-small ]]
if bash "$launch" --native-class-budget=50001 "${mode[@]}" "${args[@]}" too-large "${members[@]}" 2>large.err; then exit 1; fi
grep -Fq 'Managed class budget must be an integer 20001..50000' large.err
[[ ! -e too-large ]]
if bash "$launch" --native-class-budget=31000 "${mode[@]}" "${args[@]:0:6}" "$(printf '%064d' 0)" wrong-cert "${members[@]}" 2>cert.err; then exit 1; fi
grep -Fq 'signer does not match' cert.err
[[ ! -e wrong-cert ]]
if bash "$launch" --managed-class-budget=31000 "${mode[@]}" "${args[@]}" wrong-option "${members[@]}" 2>option.err; then exit 1; fi
grep -Fq 'Larger class budget is managed-only' option.err
[[ ! -e wrong-option ]]
if bash "$launch" --native-class-budget=31000 "${args[@]}" wrong-mode "${members[@]}" 2>mode.err; then exit 1; fi
grep -Fq 'Native class budget requires explicit scalar installed-general mode' mode.err
[[ ! -e wrong-mode ]]
# Same separate developer-owned app with a newly signed unsupported JNI descriptor.
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d blocked-app "$here/Unsupported.java"
jar cf blocked.jar -C blocked-app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output blocked-dex blocked.jar
cp unsigned.apk blocked.apk
python3 -I - <<'PY2'
from zipfile import ZipFile
with ZipFile("blocked.apk", "a") as z:
    z.write("blocked-dex/classes.dex", "classes3.dex")
PY2
"${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out blocked.signed.apk blocked.apk
if bash "$launch" --native-class-budget=31000 "${mode[@]}" "${args[@]}" blocked-out blocked.signed.apk unsigned-split.signed.apk 2>blocked.err; then exit 1; fi
grep -Fq 'unsupported installed JNI descriptor' blocked.err
[[ ! -e blocked-out ]]
bash "$launch" --native-class-budget=31000 "${mode[@]}" "${args[@]}" out "${members[@]}" 2>actual.err || { cat actual.err >&2; exit 1; }
cat actual.err >&2
python3 -I - <<'PY'
from pathlib import Path
names = Path("out/classes.txt").read_text().splitlines()
assert len(names) == 30053
assert names == sorted(["dev/ddb/external/NativeActivity$1.class", "dev/ddb/external/NativeActivity.class", "dev/ddb/external/NativeApplication.class"]
                       + [f"org/northloop/external/generated/C{i:05d}.class" for i in range(30050)])
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes((16,32,48))*32*24
PY
# Independent opt-in class and asset budgets can be combined in either order.
for order in class-first asset-first; do
    caps=(--native-class-budget=31000 --asset-split-budget=150000000)
    if [[ $order == asset-first ]]; then caps=(--asset-split-budget=150000000 --native-class-budget=31000); fi
    bash "$launch" "${caps[@]}" "${mode[@]}" "${args[@]}" "$order" "${members[@]}" 2>"$order.err" || { cat "$order.err" >&2; exit 1; }
    cmp out/classes.txt "$order/classes.txt"
    cmp out/frame.ppm "$order/frame.ppm"
done
for duplicate in class asset; do
    if [[ $duplicate == class ]]; then caps=(--native-class-budget=31000 --managed-class-budget=31000); else caps=(--asset-split-budget=150000000 --asset-split-budget=150000000); fi
    if bash "$launch" "${caps[@]}" "${mode[@]}" "${args[@]}" duplicate-"$duplicate" "${members[@]}" 2>duplicate-"$duplicate".err; then exit 1; fi
    [[ ! -e duplicate-"$duplicate" ]]
done
[[ "$before" == "$(sha256sum unsigned.signed.apk unsigned-split.signed.apk)" ]]
echo 'Verified 30,053 developer-owned signed classes, real classloader and admitted ARM64 scalar result from signed split asset, default/undersized/oversized/wrong profile, signer and unsupported JNI refusals.'
