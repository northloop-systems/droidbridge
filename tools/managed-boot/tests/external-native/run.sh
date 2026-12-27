#!/usr/bin/env bash
set -euo pipefail
umask 077
normal=false
general=false
ndk=false
payload=false
arrays=false
strings=false
dynamic=false
threads=false
multi_string=false
case "${1:-}" in
    --normal-load) normal=true; shift ;;
    --general) normal=true; general=true; shift ;;
    --ndk) normal=true; ndk=true; shift ;;
    --payload) normal=true; general=true; payload=true; shift ;;
    --arrays) normal=true; general=true; arrays=true; shift ;;
    --strings) normal=true; general=true; strings=true; shift ;;
    --dynamic) normal=true; general=true; strings=true; dynamic=true; shift ;;
    --multi-string) normal=true; general=true; multi_string=true; shift ;;
    --threads) normal=true; general=true; threads=true; shift ;;
esac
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
app_source="$here"
app_java=("$here/NativeActivity.java")
mode_flag=--installed-native
native_source="$here/native.rs"
if [[ $normal == true ]]; then
    app_source="$here/../normal-load"
    app_java=("$app_source/NativeActivity.java" "$app_source/NativeApplication.java")
    mode_flag=--installed-native-load
fi
if [[ $multi_string == true ]]; then
    app_source="$here/../external-multi-string"
    app_java=("$app_source/MultiStringActivity.java" "$app_source/MultiStringBridge.java" "$here/../normal-load/NativeApplication.java")
    native_source="$app_source/native.rs"
    mode_flag=--installed-general
elif [[ $threads == true ]]; then
    app_source="$here/../external-vm-threads"
    app_java=("$app_source/ThreadActivity.java" "$app_source/ThreadBridge.java" "$here/../normal-load/NativeApplication.java")
    native_source="$app_source/native.rs"
    mode_flag=--installed-general-threads
elif [[ $strings == true ]]; then
    app_source="$here/../external-string-returns"
    app_java=("$app_source/StringReturnActivity.java" "$app_source/StringBridge.java" "$here/../normal-load/NativeApplication.java")
    native_source="$app_source/native.rs"
    mode_flag=--installed-general
elif [[ $arrays == true ]]; then
    app_source="$here/../external-arrays"
    app_java=("$app_source/ArrayActivity.java" "$app_source/ArrayBridge.java" "$here/../normal-load/NativeApplication.java")
    native_source="$app_source/native.rs"
    mode_flag=--installed-general
elif [[ $payload == true ]]; then
    app_source="$here/../external-payload"
    app_java=("$app_source/PayloadActivity.java" "$app_source/NativePayload.java" "$here/../normal-load/NativeApplication.java")
    native_source="$app_source/native.rs"
    mode_flag=--installed-general
elif [[ $general == true ]]; then
    app_source="$here/../external-general"
    app_java=("$app_source/GeneralActivity.java" "$app_source/NativeState.java" "$app_source/NativeRead.java" "$here/../normal-load/NativeApplication.java")
    native_source="$app_source/native.rs"
    mode_flag=--installed-general
elif [[ $ndk == true ]]; then
    native_source="$here/../external-ndk/native.rs"
    app_java=("$here/../external-ndk/NativeActivity.java" "$app_source/NativeApplication.java")
fi
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
cd "$stage"
mkdir app dex assets
printf '\021\042\063' > assets/color.bin
# Build the DDB runtime and independent developer APK as separate steps.
# No APK/module is built by run-signed-apk.sh itself.
bash "$bridge/build-installed-native.sh" "$cross" "$llvm" "$lld" "$rustc" "$stage/runtime" "$bionic"
native_flags=()
if [[ $dynamic == true ]]; then native_flags+=(--cfg dynamic_helper); fi
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name ddb_fixture_jni --crate-type rlib "$bridge/src/abi.rs" -o libdeveloperjni.rlib
"$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
    --crate-name external_native --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "${native_flags[@]}" "$native_source" -o native.o
link_args=()
if [[ $strings == true || $threads == true || $multi_string == true ]]; then link_args+=("$bionic/lib64/bionic/libc.so"); fi
if [[ $ndk == true || $dynamic == true ]]; then
    "$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
        --crate-name external_color --crate-type lib --emit=obj "$here/../external-ndk/helper.rs" -o helper.o
    "$lld" -flavor gnu -m aarch64linux --no-undefined -shared --soname libexternal_color.so -o libexternal_color.so helper.o
    if [[ $dynamic == true ]]; then
        link_args+=("$bionic/lib64/bionic/libdl.so")
    else
        bash "$bridge/build-installed-ndk.sh" "$rustc" "$lld" "$bionic" "$stage/ndk"
        link_args=(-rpath '$ORIGIN' libexternal_color.so "$stage/ndk/libandroid.so" "$stage/ndk/liblog.so" "$bionic/lib64/bionic/libc.so")
    fi
fi
"$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so -o libexternal_entry.so native.o "${link_args[@]}"
readelf -h libexternal_entry.so | grep 'Machine:.*AArch64'
"$sdk/aapt2" link -I "$platform" --manifest "$app_source/AndroidManifest.xml" -o unsigned.apk
"$sdk/aapt2" link -I "$platform" --manifest "$here/SplitManifest.xml" -A assets -o unsigned-split.apk
javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d app "${app_java[@]}"
jar cf input.jar -C app .
java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output dex input.jar
python3 -I - <<'PY'
from zipfile import ZipFile
with ZipFile("unsigned.apk", "a") as z:
    z.write("dex/classes.dex", "classes.dex")
    z.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY
keytool -genkeypair -keystore test.p12 -storepass fixture -alias test -keyalg RSA -dname CN=ExternalNativeDeveloper -validity 2
signer=(java -jar "$sdk/lib/apksigner.jar")
packages=(unsigned unsigned-split)
if [[ $ndk == true || $dynamic == true ]]; then
    "$sdk/aapt2" link -I "$platform" --manifest "$here/../external-ndk/NativeSplitManifest.xml" -o unsigned-native.apk
    if [[ $dynamic == true ]]; then
        # A manifest-only ABI split has no resources.arsc to dump.
        python3 -I - <<'PY2'
from zipfile import ZipFile
with ZipFile("unsigned-native.apk") as archive:
    manifest = archive.read("AndroidManifest.xml")
with ZipFile("unsigned-native.apk", "w") as archive:
    archive.writestr("AndroidManifest.xml", manifest)
PY2
    fi
    python3 -I - <<'PY2'
from zipfile import ZipFile
with ZipFile("unsigned-native.apk", "a") as archive:
    archive.write("libexternal_color.so", "lib/arm64-v8a/libexternal_color.so")
PY2
    packages+=(unsigned-native)
fi
members=()
for apk in "${packages[@]}"; do
    members+=("$apk.signed.apk")
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$apk.signed.apk" "$apk.apk"
done
cert=$("${signer[@]}" verify --print-certs unsigned.signed.apk | sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
before=$(sha256sum "${members[@]}")
# Optional private authored artifact receipt for independent reviewers; never copy signing key.
if [[ -n ${DDB_EXTERNAL_TEST_RECEIPT_DIR:-} ]]; then
    mkdir -m 700 -- "$DDB_EXTERNAL_TEST_RECEIPT_DIR"
    cp -- "${members[@]}" "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"
    chmod 400 "$DDB_EXTERNAL_TEST_RECEIPT_DIR/"*.apk
    printf '%s\n' "$cert" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/cert.sha256"
    printf '%s\n' "$before" > "$DDB_EXTERNAL_TEST_RECEIPT_DIR/SHA256SUMS"
fi
args=("$sdk" "$platform" "$converter" "$reader" "$renderer" dev.ddb.external "$cert")
mode=("$mode_flag" libexternal_entry.so "$stage/runtime" "$qemu" "$cross" "$llvm" "$lld" "$bionic")
if [[ $ndk == true ]]; then mode=(--ndk-scalar-v1 "$stage/ndk" 16777216 "${mode[@]}"); fi
if [[ $dynamic == true ]]; then
    if readelf -d libexternal_entry.so | grep -F 'libexternal_color.so'; then exit 1; fi
    if bash "$launch" "${mode[@]}" "${args[@]}" unselected "${members[@]}" 2>unselected.err; then exit 1; fi
    grep -Fq 'unselected native modules outside admitted dependency graph' unselected.err
    [[ ! -e unselected ]]
    mode=(--dynamic-module=libexternal_color.so "${mode[@]}")
fi
bash "$launch" "${mode[@]}" "${args[@]}" out "${members[@]}" 2>launch.stderr || { cat launch.stderr >&2; exit 1; }
cat launch.stderr >&2
python3 - "$normal" "$general" "$ndk" "$payload" "$arrays" "$strings" "$threads" "$multi_string" <<'PY'
from pathlib import Path
import sys
rgb = (134,35,48) if sys.argv[3] == "true" else (16,32,48)
assert Path("out/frame.ppm").read_bytes() == b"P6\n32 24\n255\n" + bytes(rgb)*32*24
expected = ["dev/ddb/external/NativeActivity$1.class", "dev/ddb/external/NativeActivity.class"]
if sys.argv[1] == "true":
    expected += ["dev/ddb/external/NativeActivity$2.class", "dev/ddb/external/NativeApplication.class"]
if sys.argv[2] == "true":
    expected = ["dev/ddb/external/" + x + ".class" for x in
        ("GeneralActivity", "GeneralActivity$1", "NativeApplication", "NativeState", "NativeRead")]
if sys.argv[4] == "true":
    expected = ["dev/ddb/external/" + x + ".class" for x in
        ("PayloadActivity", "PayloadActivity$1", "NativeApplication", "NativePayload")]
if sys.argv[5] == "true":
    expected = ["dev/ddb/external/" + x + ".class" for x in
        ("ArrayActivity", "ArrayActivity$1", "NativeApplication", "ArrayBridge")]
if sys.argv[6] == "true":
    expected = ["dev/ddb/external/" + x + ".class" for x in
        ("StringReturnActivity", "StringReturnActivity$1", "NativeApplication", "StringBridge")]
if sys.argv[7] == "true":
    expected = ["dev/ddb/external/" + x + ".class" for x in
        ("ThreadActivity", "ThreadActivity$1", "NativeApplication", "ThreadBridge")]
if sys.argv[8] == "true":
    expected = ["dev/ddb/external/" + x + ".class" for x in
        ("MultiStringActivity", "MultiStringActivity$1", "NativeApplication", "MultiStringBridge")]
assert Path("out/classes.txt").read_text().splitlines() == sorted(expected)
PY
if [[ $dynamic == true ]]; then
    grep -Fq 'DDB verified dynamic module: libexternal_color.so' launch.stderr
    [[ "$before" == "$(sha256sum "${members[@]}")" ]]
    echo 'Verified signed ARM64 split dlopen and dlsym, constructor-derived frame and default refusal.'
    exit 0
fi
if bash "$launch" "${args[@]}" refused "${members[@]}" 2>refused.err; then exit 1; fi
grep -q 'native admission required' refused.err
[[ ! -e refused && "$before" == "$(sha256sum "${members[@]}")" ]]
if [[ $normal == true && $general != true && $ndk != true ]]; then
    # Same immutable native module and DEX, different newly signed manifest.
    for load_mode in invalid skip; do
        sed "s/android:value=\"external_entry\"/android:value=\"$load_mode\"/" "$app_source/AndroidManifest.xml" > "$load_mode.xml"
        "$sdk/aapt2" link -I "$platform" --manifest "$load_mode.xml" -o "$load_mode.apk"
        python3 -I - "$load_mode.apk" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
        "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$load_mode.signed.apk" "$load_mode.apk"
        if bash "$launch" "${mode[@]}" "${args[@]}" "$load_mode-out" "$load_mode.signed.apk" unsigned-split.signed.apk > "$load_mode.stdout" 2> "$load_mode.stderr"; then exit 1; fi
        [[ ! -e "$load_mode-out" ]]
        if [[ $load_mode == invalid ]]; then
            grep -Fq 'library not present in the admitted native entry: invalid' "$load_mode.stderr"
        else
            grep -Fq 'admitted application did not complete normal native library loading' "$load_mode.stderr"
        fi
    done
    echo 'Verified ordinary Application System.loadLibrary, Activity initializer native call, duplicate idempotence and invalid/missing load refusal.'
fi
if [[ $general == true && $payload != true && $arrays != true && $strings != true && $threads != true && $multi_string != true ]]; then
    mkdir extra-classes extra-dex
    javac -source 8 -target 8 -Xlint:all,-options -Werror -cp "$platform" -d extra-classes "$app_source/Unregistered.java"
    cp input.jar extra.jar
    jar uf extra.jar -C extra-classes .
    java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 --lib "$platform" --min-api 28 --output extra-dex extra.jar
    "$sdk/aapt2" link -I "$platform" --manifest "$app_source/AndroidManifest.xml" -o incomplete.apk
    python3 -I - <<'PY2'
from zipfile import ZipFile
with ZipFile("incomplete.apk", "a") as archive:
    archive.write("extra-dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out incomplete.signed.apk incomplete.apk
    if bash "$launch" "${mode[@]}" "${args[@]}" incomplete-out incomplete.signed.apk unsigned-split.signed.apk 2>incomplete.err; then exit 1; fi
    grep -Fq 'multi-class guest JNI_OnLoad registration not accepted' incomplete.err
    [[ ! -e incomplete-out ]]
    echo 'Verified signed DEX native declaration absent from actual JNI_OnLoad registration aborts before frame.'
fi
if [[ $payload == true ]]; then
    for rejected in foreign oversize; do
        sed "s/android:value=\"normal\"/android:value=\"$rejected\"/" "$app_source/AndroidManifest.xml" > "$rejected.xml"
        "$sdk/aapt2" link -I "$platform" --manifest "$rejected.xml" -o "$rejected.apk"
        python3 -I - "$rejected.apk" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
        "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$rejected.signed.apk" "$rejected.apk"
        if bash "$launch" "${mode[@]}" "${args[@]}" "$rejected-out" "$rejected.signed.apk" unsigned-split.signed.apk 2>"$rejected.err"; then exit 1; fi
        [[ ! -e "$rejected-out" ]]
        if [[ $rejected == foreign ]]; then
            grep -Fq 'DDB unsupported JNI object argument: class is outside admitted declarations' "$rejected.err"
        else
            grep -Fq 'DDB unsupported JNI String argument: exceeds bounds or actual JNI conversion failed' "$rejected.err"
        fi
    done
    echo 'Verified bounded real UTF16/MUTF8 JNI pointers, nullable strings, exact admitted object alias/different receiver, signed multiargument primitive extremes and unadmitted object/oversized String refusal.'
fi
if [[ $arrays == true ]]; then
    for rejected in too-many-bytes too-many-ints region wrong-return; do
        sed "s/android:value=\"normal\"/android:value=\"$rejected\"/" "$app_source/AndroidManifest.xml" > "$rejected.xml"
        "$sdk/aapt2" link -I "$platform" --manifest "$rejected.xml" -o "$rejected.apk"
        python3 -I - "$rejected.apk" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
        "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$rejected.signed.apk" "$rejected.apk"
        if bash "$launch" "${mode[@]}" "${args[@]}" "$rejected-out" "$rejected.signed.apk" unsigned-split.signed.apk 2>"$rejected.err"; then exit 1; fi
        [[ ! -e "$rejected-out" ]]
        # A rejection must come from native bridge admission, not a managed
        # AssertionError after silently accepting the unsupported operation.
        ! grep -Eq 'oversized byte array accepted|oversized int array accepted|out-of-range region accepted|wrong JNI array return accepted' "$rejected.err"
        case "$rejected" in
            too-many-bytes|too-many-ints) grep -Fq 'DDB unsupported JNI array argument: type, length, or region exceeds admitted bounds' "$rejected.err" ;;
            region) grep -Fq 'DDB JNI array region refused: bounds or type' "$rejected.err" ;;
            wrong-return) grep -Eq 'DDB JNI array return refused: (stale or wrong local array reference|wrong array type)' "$rejected.err" ;;
        esac
    done
    echo 'Verified actual JNI byte/int array mutation and writeback, new/alias/null real reference returns, bounded input and invalid region/return refusal.'
fi
if [[ $strings == true ]]; then
    for rejected in invalid wrong stale; do
        sed "s/android:value=\"normal\"/android:value=\"$rejected\"/" "$app_source/AndroidManifest.xml" > "$rejected.xml"
        "$sdk/aapt2" link -I "$platform" --manifest "$rejected.xml" -o "$rejected.apk"
        python3 -I - "$rejected.apk" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
        "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$rejected.signed.apk" "$rejected.apk"
        if bash "$launch" "${mode[@]}" "${args[@]}" "$rejected-out" "$rejected.signed.apk" unsigned-split.signed.apk 2>"$rejected.err"; then exit 1; fi
        [[ ! -e "$rejected-out" ]]
        ! grep -Eq 'invalid UTF8 accepted|wrong reference accepted|stale reference accepted' "$rejected.err"
        if [[ $rejected == invalid ]]; then
            grep -Fq 'DDB JNI NewStringUTF refused: malformed modified UTF-8 or bounds' "$rejected.err"
        else
            grep -Fq 'DDB JNI String return refused: stale or wrong local reference' "$rejected.err"
        fi
    done
    echo 'Verified actual JNI NewString/NewStringUTF real JVM references, input alias, null return, strict modified UTF8 and wrong/stale reference refusal.'
fi
if [[ $multi_string == true ]]; then
    for rejected in oversize stale wrong-pointer stale-reflection unknown-getter oversize-objects; do
        sed "s/android:value=\"normal\"/android:value=\"$rejected\"/" "$app_source/AndroidManifest.xml" > "$rejected.xml"
        "$sdk/aapt2" link -I "$platform" --manifest "$rejected.xml" -o "$rejected.apk"
        python3 -I - "$rejected.apk" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
        "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$rejected.signed.apk" "$rejected.apk"
        if bash "$launch" "${mode[@]}" "${args[@]}" "$rejected-out" "$rejected.signed.apk" unsigned-split.signed.apk 2>"$rejected.err"; then exit 1; fi
        [[ ! -e "$rejected-out" ]]
        ! grep -Eq 'oversized second String accepted|stale String accepted|wrong String pointer accepted' "$rejected.err"
        case "$rejected" in
            oversize) grep -Fq 'DDB unsupported JNI second String argument: exceeds bounds or actual JNI conversion failed' "$rejected.err" ;;
            stale) grep -Fq 'DDB JNI String argument refused: stale or wrong local reference' "$rejected.err" ;;
            wrong-pointer) grep -Fq 'DDB JNI String release refused: wrong reference or borrowed pointer' "$rejected.err" ;;
            stale-reflection) grep -Fq 'DDB JNI reflection refused: stale or foreign local return' "$rejected.err" ;;
            unknown-getter) grep -Fq 'DDB JNI reflection refused: unsupported Method getter' "$rejected.err" ;;
            oversize-objects) grep -Fq 'DDB JNI reflection refused: Object[] exceeds argument bound' "$rejected.err" ;;
        esac
    done
    echo 'Verified signed JNI four-scalar calls, scoped Method callbacks, Object[] identity and two UTF16/MUTF8 Strings. Oversize, stale, wrong-pointer and unsupported getter controls refused.'
fi
if [[ $threads == true ]]; then
    [[ $(grep -Fc 'DDB attached real HotSpot native worker thread' launch.stderr) == 2 &&
       $(grep -Fc 'DDB detached real HotSpot native worker thread (GetEnv detached)' launch.stderr) == 2 ]]
    for rejected in leak wrong; do
        sed "s/android:value=\"normal\"/android:value=\"$rejected\"/" "$app_source/AndroidManifest.xml" > "$rejected.xml"
        "$sdk/aapt2" link -I "$platform" --manifest "$rejected.xml" -o "$rejected.apk"
        python3 -I - "$rejected.apk" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("libexternal_entry.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
        "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$rejected.signed.apk" "$rejected.apk"
        if bash "$launch" "${mode[@]}" "${args[@]}" "$rejected-out" "$rejected.signed.apk" unsigned-split.signed.apk 2>"$rejected.err"; then exit 1; fi
        [[ ! -e "$rejected-out" ]]
        if [[ $rejected == leak ]]; then
            grep -Fq 'DDB JNI worker still attached at native return' "$rejected.err"
        else
            grep -Fq 'DDB JNI owner environment used from wrong thread' "$rejected.err"
        fi
    done
    "$rustc" --edition=2021 -D warnings -C panic=abort --target=aarch64-linux-android -C relocation-model=pic -C opt-level=2 \
        --cfg late_attach --crate-name external_late_native --crate-type lib --emit=obj --extern ddb_fixture_jni=libdeveloperjni.rlib "$native_source" -o late.o
    "$lld" -flavor gnu -m aarch64linux --no-undefined -shared -z noexecstack --soname libexternal_entry.so -o late.so late.o "$bionic/lib64/bionic/libc.so"
    "$sdk/aapt2" link -I "$platform" --manifest "$app_source/AndroidManifest.xml" -o late.apk
    python3 -I - <<'PY2'
from zipfile import ZipFile
with ZipFile("late.apk", "a") as archive:
    archive.write("dex/classes.dex", "classes.dex")
    archive.write("late.so", "lib/arm64-v8a/libexternal_entry.so")
PY2
    "${signer[@]}" sign --ks test.p12 --ks-pass pass:fixture --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out late.signed.apk late.apk
    if bash "$launch" "${mode[@]}" "${args[@]}" late-out late.signed.apk unsigned-split.signed.apk 2>late.err; then exit 1; fi
    [[ ! -e late-out ]]
    grep -Fq 'DDB unsupported JNI worker attachment outside admitted primitive call or concurrent lease' late.err
    echo 'Verified two actual Bionic pthread to HotSpot worker attach/GetEnv/GetJavaVM/detach cycles, owner identity, leaked/wrong-thread/late attachment rejection.'

fi
if [[ $ndk == true ]]; then
    grep -Fq '[DDB android log 4] DDB-external-ndk: native helper and configuration accepted' launch.stderr
    grep -Fq '[DDB android log 4] DDB-external-ndk: native Looper poll/callback/thread wake accepted' launch.stderr
    if bash "$launch" "${mode[@]}" "${args[@]}" missing-helper unsigned.signed.apk unsigned-split.signed.apk 2>missing-helper.err; then exit 1; fi
    grep -Fq 'unsupported or missing installed native dependency: libexternal_color.so' missing-helper.err
    [[ ! -e missing-helper ]]
    if bash "$launch" "${mode[@]:3}" "${args[@]}" missing-registry "${members[@]}" 2>missing-registry.err; then exit 1; fi
    grep -Eq 'unsupported or missing installed native dependency: lib(android|log)\.so' missing-registry.err
    [[ ! -e missing-registry ]]
    tiny_mode=("${mode[@]}")
    tiny_mode[2]=128
    if bash "$launch" "${tiny_mode[@]}" "${args[@]}" tiny-budget "${members[@]}" 2>tiny-budget.err; then exit 1; fi
    grep -Fq 'invalid, shadowing, duplicate or oversized installed native module' tiny-budget.err
    [[ ! -e tiny-budget ]]
    echo 'Verified signed helper split, actual constructor, log output and AConfiguration, missing helper/registry and native budget refusals.'
fi
echo 'Verified independent developer-signed ARM64 APK through external launcher; actual native scalar results derive frame from signed split asset; managed-only refusal and originals unchanged.'
