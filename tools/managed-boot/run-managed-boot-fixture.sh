#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C

if [[ $# -lt 10 || $# -gt 14 ]]; then
    echo "Usage: $0 DDB_MANAGED_FIXTURE SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR NEW_OUTPUT_DIR QEMU_AARCH64 ARM64_SYSROOT LIBLLVM_19 RUST_LLD RUSTC [BIONIC_FIXTURE_ROOT [--gles [--interaction [--audio]]]]" >&2
    exit 1
fi
runtime=$(realpath "$1")
if [[ -z ${DDB_SIGNED_ASSET_READER:-} ]]; then
    echo 'Set DDB_SIGNED_ASSET_READER to the built ddb-nested-apk-reader.' >&2
    exit 1
fi
asset_reader=$(realpath -- "$DDB_SIGNED_ASSET_READER")
[[ -f "$asset_reader" && -x "$asset_reader" ]]
sdk=$(realpath "$2")
platform=$(realpath "$3")
translator=$(realpath "$4")
output=$(realpath -m "$5")
source_dir=$(cd -- "$(dirname -- "$0")" && pwd)
java_bin=$(realpath "$(command -v java)")
java_home=$(cd -- "$(dirname -- "$java_bin")/.." && pwd)
bridge="$source_dir/../live-jni-bridge"
guest_args=("$6" "$7" "$8" "$9")
bionic_args=()
gles_args=()
interaction=false
audio=false
if [[ $# == 14 ]]; then
    [[ ${14} == --audio ]]
    audio=true
fi
java_args=()
activity=fixture
if [[ $# -ge 13 ]]; then
    [[ ${13} == --interaction ]]
    interaction=true
    java_args=(--interaction)
    activity=interactive
fi
gles="$source_dir/../gles-probe"
if [[ $# -ge 12 ]]; then
    [[ ${12} == --gles ]]
    gles_args=(--gles)
    if [[ $interaction == true ]]; then gles_args+=(--interaction); fi
    if [[ $audio == true ]]; then gles_args+=(--audio); fi
fi
harness=linux_jni_harness
if [[ $# -ge 11 ]]; then
    bionic_args=("$(realpath -- "${11}")")
    harness=bionic_jni_harness
fi
native_deps="${DDB_AUTHORED_NATIVE_DEPS:-0}"
[[ $native_deps == 0 || ($native_deps == 1 && ${#bionic_args[@]} == 1) ]]
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/app-classes" "$stage/compat-classes" "$stage/dex" "$stage/convert-in" "$stage/convert-out" \
    "$stage/boot-in" "$stage/boot-out" "$stage/guest-in" "$stage/generated-api" "$stage/asset-service-classes"

if [[ -e "$output" || -L "$output" ]]; then
    echo "Fixture output must be a new directory." >&2
    exit 1
fi

pin() {
    local digest
    digest=$(sha256sum -- "$1")
    [[ ${digest%% *} == "$2" ]] || { echo "Fixture tool digest mismatch: $1" >&2; return 1; }
}
pin "$sdk/aapt2" d1096e11aba9c974644369ee3c50d239acac3f3428ffa928e5b9c14dfb7a57de
pin "$sdk/lib/d8.jar" 305622ad00535684534eb8f742cbf5e628a9abc09d8ea4d39d1babb95bf0cee5
pin "$sdk/lib/apksigner.jar" 00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7
pin "$sdk/lib64/libc++.so" 71c9f5d2e9d6e3e1875340c20a2f6b750c2c7f54f730f5fb7f1fd1d0877c8d6f
pin "$platform" 4566663c3876e022b4fa4ced8c8697c4ab1688267f090114fd92d027b32e619b
pin "$sdk/zipalign" a205d94a45c8522ca1b571dcbe190df145c818f0a29dfb366e4dd78eef4f56a7
pin "$translator" 19fd457fe30929d6c49f9868a1d3bb19c73bc4b13b76f190bb073dde6d274ed4

host_java() {
    unshare -Urn -- timeout --kill-after=2s 35s "$java_bin" \
        -XX:ActiveProcessorCount=1 -Xmx256m -Djava.awt.headless=true "$@"
}

# Two distinct authored identities; actual admission derives from signed bytes.
fixture_package=org.northloop.ddb.fixture
fixture_component=org.northloop.ddb.fixture.BootActivity
fixture_method=nativeBridge
fixture_lib=libddb_fixture_jni.so
case "${DDB_AUTHORED_FIXTURE_VARIANT:-classic}" in
    classic) ;;
    alternative)
        fixture_package=dev.ddb.alternate
        fixture_component=dev.ddb.alternate.AlternateActivity
        fixture_method=advanceNative
        fixture_lib=libalternate_entry.so
        ;;
    *) echo "Unknown authored fixture variant" >&2; exit 1 ;;
esac
mkdir -p "$stage/fixture-profile"
unshare -Urn -- python3 -I - "$source_dir" "$activity" "$stage/fixture-profile"     "$fixture_package" "$fixture_component" "$fixture_method" <<'PY2'
from pathlib import Path
import sys
src, variant, out, package, component, method = sys.argv[1:]
src, out = Path(src), Path(out)
name = component.rsplit('.', 1)[1]
for path, target in (
    (src / "fixture/AndroidManifest.xml", "AndroidManifest.xml"),
    (src / "fixture/AssetSplitManifest.xml", "AssetSplitManifest.xml"),
    (src / "fixture/NativeSplitManifest.xml", "NativeSplitManifest.xml"),
    (src / variant / "src/org/northloop/ddb/fixture/BootActivity.java", name + ".java"),
    (src / "fixture/src/org/northloop/ddb/fixture/StartupWitness.java", "StartupWitness.java"),
):
    text = path.read_text()
    (out / target).write_text(text.replace("org.northloop.ddb.fixture", package)
        .replace("BootActivity", name).replace("nativeBridge", method))
PY2
export DDB_FIXTURE_CLASS="${fixture_component//./\/}"
export DDB_FIXTURE_METHOD="$fixture_method"
export DDB_FIXTURE_LIB="$fixture_lib"
# Negative controls mutate only explicitly authored regression declarations.
# They never broaden package admission or change an Android payload at runtime.
case "${DDB_AUTHORED_FIXTURE_FAULT:-none}" in
    none) ;;
    guest-class) export DDB_FIXTURE_CLASS="$DDB_FIXTURE_CLASS"_Wrong ;;
    guest-method) export DDB_FIXTURE_METHOD="$fixture_method"_Wrong ;;
    wrong-secondary)
        sed -i "s/${fixture_method}Read/${fixture_method}ReadWrong/g" "$stage/fixture-profile/${fixture_component##*.}.java"
        ;;
    duplicate-descriptor)
        sed -i '/private static native int .*Read();/a\    private static native int duplicateRead();' "$stage/fixture-profile/${fixture_component##*.}.java"
        ;;
    missing-declaration)
        sed -i '/private static native void .*Reset();/d; /        .*Reset();/d; /throw new IllegalStateException("typed native void side effect");/d' "$stage/fixture-profile/${fixture_component##*.}.java"
        ;;
    unsupported-descriptor)
        sed -i 's/String witness/Object witness/g' "$stage/fixture-profile/${fixture_component##*.}.java"
        ;;
    *) echo "Unknown authored fixture declaration control" >&2; exit 1 ;;
esac

bash "$bridge/build-fixture.sh" --asset-pipes "$7" "$8" "$9" "${10}" "$stage/native" "${bionic_args[@]}" "${gles_args[@]}"

# Build both manifests/resources before compiling the APK's own classes. The
# negative is authored and freshly signed with the same DEX/native bytes.
unshare -Urn -- "$sdk/aapt2" compile --dir "$source_dir/fixture/res" -o "$stage/authored-res.zip"
unshare -Urn -- "$sdk/aapt2" link -I "$platform" --manifest "$stage/fixture-profile/AndroidManifest.xml" \
    -A "$source_dir/fixture/assets" -R "$stage/authored-res.zip" --auto-add-overlay \
    --java "$stage/generated-api" -o "$stage/unsigned.apk"
unshare -Urn -- "$sdk/aapt2" link -I "$platform" --manifest "$stage/fixture-profile/AssetSplitManifest.xml" \
    -A "$source_dir/fixture/split-assets" -o "$stage/unsigned-asset-split.apk"
unshare -Urn -- "$sdk/zipalign" -p -f 4 "$stage/unsigned-asset-split.apk" "$stage/unsigned-asset-split.aligned.apk"
if [[ $native_deps == 1 ]]; then
    # Freshly signed wrong-version control uses exactly the same native bytes.
    sed 's/android:versionCodeMajor="2"/android:versionCodeMajor="3"/' \
        "$stage/fixture-profile/NativeSplitManifest.xml" > "$stage/NativeSplitMismatch.xml"
    for manifest in "$stage/fixture-profile/NativeSplitManifest.xml" "$stage/NativeSplitMismatch.xml"; do
        native_suffix=native-split
        if [[ $manifest == "$stage/NativeSplitMismatch.xml" ]]; then native_suffix=native-mismatch; fi
        unshare -Urn -- "$sdk/aapt2" link -I "$platform" --manifest "$manifest" \
            -o "$stage/unsigned-$native_suffix.apk"
        unshare -Urn -- python3 -I - "$stage/unsigned-$native_suffix.apk" "$stage/native/libddb_fixture_helper.so" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1], "a") as z:
    z.write(sys.argv[2], "lib/arm64-v8a/libddb_fixture_helper.so")
PY2
        unshare -Urn -- "$sdk/zipalign" -p -f 4 "$stage/unsigned-$native_suffix.apk" "$stage/unsigned-$native_suffix.aligned.apk"
    done
    readelf -d "$stage/native/$fixture_lib" | grep -F 'Shared library: [libddb_fixture_helper.so]' >/dev/null
fi
# Package-owned negatives only: one required provider refuses, and an
# otherwise provider-free launcher inherits an application permission.
unshare -Urn -- python3 -I - "$stage/fixture-profile/AndroidManifest.xml" "$stage" <<'PY2'
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
original, stage = map(Path, sys.argv[1:])
android = "http://schemas.android.com/apk/res/android"
attr = "{" + android + "}"
ET.register_namespace("android", android)

def app(tree):
    result = tree.getroot().find("application")
    if result is None:
        raise SystemExit("authored application declaration missing")
    return result

tree = ET.parse(original)
meta = [x for x in app(tree).findall("provider/meta-data") if x.get(attr + "name") == "fixture.startup_ok"]
if len(meta) != 1 or meta[0].get(attr + "value") != "@bool/startup_enabled":
    raise SystemExit("authored provider receipt metadata missing")
meta[0].set(attr + "value", "false")
tree.write(stage / "AndroidManifest.provider-reject.xml", encoding="utf-8")

tree = ET.parse(original)
application = app(tree)
for provider in application.findall("provider"):
    application.remove(provider)
application.set(attr + "permission", "org.northloop.ddb.fixture.PROTECTED")
tree.write(stage / "AndroidManifest.permission-reject.xml", encoding="utf-8")
PY2
for negative in provider-reject permission-reject; do
    unshare -Urn -- "$sdk/aapt2" link -I "$platform" --manifest "$stage/AndroidManifest.$negative.xml" \
        -A "$source_dir/fixture/assets" -R "$stage/authored-res.zip" --auto-add-overlay -o "$stage/unsigned-$negative.apk"
done

host_java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -Xlint:all,-options -Werror \
    -cp "$platform" -d "$stage/app-classes" "$stage/fixture-profile/${fixture_component##*.}.java" \
    "$stage/fixture-profile/StartupWitness.java" \
    "$stage/generated-api/${fixture_package//./\/}/R.java"
find "$source_dir/api" "$source_dir/../../runtime/android-threading/src" "$source_dir/../../runtime/android-package-assets/src" -name '*.java' | sort > "$stage/api-sources"
host_java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -Xlint:all,-options -Werror \
    -d "$stage/compat-classes" "@$stage/api-sources"
host_java -m jdk.jartool/sun.tools.jar.Main --create --file "$stage/authored-input.jar" -C "$stage/app-classes" .
host_java -m jdk.jartool/sun.tools.jar.Main --create --file "$stage/compat.jar" -C "$stage/compat-classes" .
host_java -cp "$sdk/lib/d8.jar" com.android.tools.r8.D8 \
    --lib "$platform" --min-api 28 --output "$stage/dex" "$stage/authored-input.jar"
for which in unsigned unsigned-provider-reject unsigned-permission-reject; do
    unshare -Urn -- python3 -I - "$stage/$which.apk" "$stage/dex/classes.dex" "$stage/native/$fixture_lib" "$fixture_lib" <<'PY2'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "a") as z:
    z.write(sys.argv[2], "classes.dex")
    z.write(sys.argv[3], "lib/arm64-v8a/" + sys.argv[4])
PY2
    unshare -Urn -- "$sdk/zipalign" -p -f 4 "$stage/$which.apk" "$stage/$which.aligned.apk"
done

# This generated signer is for the original fixture only, never an actual user app.
unshare -Urn -- "$java_home/bin/keytool" -genkeypair -storetype PKCS12 -keystore "$stage/fixture-key.p12" \
    -storepass ddb-fixture-only -keypass ddb-fixture-only -alias ddb-fixture -keyalg RSA -keysize 2048 \
    -dname 'CN=DDB Authored Synthetic Fixture' -validity 3650 -noprompt >&2
sign_apk() {
    host_java -jar "$sdk/lib/apksigner.jar" sign --ks "$stage/fixture-key.p12" --ks-key-alias ddb-fixture \
        --ks-pass pass:ddb-fixture-only --key-pass pass:ddb-fixture-only \
        --min-sdk-version 24 --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out "$2" "$1"
    host_java -jar "$sdk/lib/apksigner.jar" verify --min-sdk-version 24 --verbose --print-certs "$2" > "$3"
    grep -F 'Verified using v2 scheme (APK Signature Scheme v2): true' "$3" >/dev/null
    grep -F 'Signer #1 certificate DN: CN=DDB Authored Synthetic Fixture' "$3" >/dev/null
}
sign_apk "$stage/unsigned.aligned.apk" "$stage/convert-in/fixture.apk" "$stage/signing.txt"
sign_apk "$stage/unsigned-asset-split.aligned.apk" "$stage/asset-split.apk" "$stage/asset-split-signing.txt"
if [[ $native_deps == 1 ]]; then
    for native_suffix in native-split native-mismatch; do
        sign_apk "$stage/unsigned-$native_suffix.aligned.apk" "$stage/$native_suffix.apk" "$stage/$native_suffix-signing.txt"
    done
fi
for negative in provider-reject permission-reject; do
    sign_apk "$stage/unsigned-$negative.aligned.apk" "$stage/$negative.apk" "$stage/$negative-signing.txt"
    unshare -Urn -- python3 -I - "$stage/convert-in/fixture.apk" "$stage/$negative.apk" "$fixture_lib" <<'PY2'
from zipfile import ZipFile
import sys
with ZipFile(sys.argv[1]) as normal, ZipFile(sys.argv[2]) as rejected:
    for name in ("classes.dex", "lib/arm64-v8a/" + sys.argv[3], "resources.arsc", "assets/fixture/palette.rgb"):
        if normal.read(name) != rejected.read(name):
            raise SystemExit("startup control must differ only in its signed manifest")
    if normal.read("AndroidManifest.xml") == rejected.read("AndroidManifest.xml"):
        raise SystemExit("startup control manifest did not change")
PY2
done
unshare -Urn -- "$sdk/aapt2" dump badging "$stage/convert-in/fixture.apk" > "$stage/badging.txt"
admission=$(unshare -Urn -- "$runtime" admitted-profile "$stage/convert-in/fixture.apk" "$stage/badging.txt")
read -r package component admitted_lib <<<"$admission"
[[ $package == "$fixture_package" && $component == "$fixture_component" && $admitted_lib == "$fixture_lib" ]]
unshare -Urn -- unzip -p "$stage/convert-in/fixture.apk" assets/fixture/palette.rgb > "$stage/palette.rgb"
unshare -Urn -- "$runtime" palette "$stage/palette.rgb" >/dev/null

# The converter receives the signed DEX package and type references, never authored JVM classes.
cp "$translator" "$stage/convert-in/converter.jar"
cp "$stage/compat.jar" "$stage/convert-in/compat.jar"
bash "$bridge/jvm-child.sh" "$java_home" "$stage/convert-in" "$stage/convert-out" \
    -jar /input/converter.jar /input/fixture.apk /out/guest.jar --classpath /input/compat.jar --threads 1 >&2
find "$stage/app-classes" -name '*.class' -printf '%P\n' | sort > "$stage/authored-class-list.txt"
unshare -Urn -- python3 -I - "$stage/convert-in/fixture.apk" "$stage/convert-out/guest.jar" "$stage/translated-classes.txt" \
    "$stage/authored-class-list.txt" "$admitted_lib" <<'PY'
from pathlib import Path
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as apk:
    entries = set(apk.namelist())
    assert {"classes.dex", "AndroidManifest.xml", "assets/fixture/palette.rgb"} <= entries
    assert not any(n.endswith(".class") for n in entries)
    assert {n for n in entries if n.startswith("lib/")} == {"lib/arm64-v8a/" + sys.argv[5]}
with zipfile.ZipFile(sys.argv[2]) as guest:
    classes = sorted(n for n in guest.namelist() if n.endswith(".class"))
    expected = Path(sys.argv[4]).read_text(encoding="ascii").splitlines()
    assert len(expected) >= 10 and classes == expected, classes
Path(sys.argv[3]).write_text("\n".join(classes) + "\n", encoding="ascii")
PY
cp "$stage/convert-out/guest.jar" "$stage/boot-in/guest.jar"
cp "$stage/compat.jar" "$stage/boot-in/compat.jar"
cp "$stage/native/libddb_live_jni.so" "$stage/boot-in/"
cp "$stage/native/$harness" "$stage/guest-in/"
if [[ $native_deps == 0 ]]; then
    unshare -Urn -- unzip -p "$stage/convert-in/fixture.apk" "lib/arm64-v8a/$admitted_lib" > "$stage/guest-in/libddb_admitted_module.so"
    cmp "$stage/native/$admitted_lib" "$stage/guest-in/libddb_admitted_module.so"
fi
if [[ ${#gles_args[@]} -ge 1 ]]; then
    cp "$stage/native/libEGL.so" "$stage/native/libGLESv3.so" "$stage/guest-in/"
    if [[ $audio == true ]]; then cp "$stage/native/libOpenSLES.so" "$stage/guest-in/"; fi
fi
startup_reports() {
    unshare -Urn -- "$sdk/aapt2" dump xmltree "$1" --file AndroidManifest.xml > "$2/AndroidManifest.dump"
    unshare -Urn -- "$sdk/aapt2" dump resources "$1" > "$2/resources.dump"
}
startup_reports "$stage/convert-in/fixture.apk" "$stage/boot-in"
for negative in provider-reject permission-reject; do
    mkdir -m 700 "$stage/bi-$negative" "$stage/boot-out-$negative"
    cp "$stage/boot-in/guest.jar" "$stage/boot-in/compat.jar" "$stage/boot-in/libddb_live_jni.so" "$stage/bi-$negative/"
    startup_reports "$stage/$negative.apk" "$stage/bi-$negative"
    cmp "$stage/boot-in/resources.dump" "$stage/bi-$negative/resources.dump"
done
for input in "$stage/boot-in" "$stage/bi-provider-reject" "$stage/bi-permission-reject"; do
    test "$(find "$input" -mindepth 1 -maxdepth 1 -type f -printf '%f\n' | sort)" = \
        "$(printf 'AndroidManifest.dump\ncompat.jar\nguest.jar\nlibddb_live_jni.so\nresources.dump')"
done
boot_input="$stage/boot-in"
asset_src="$source_dir/../nested-apk-proof/src"
host_java -m jdk.compiler/com.sun.tools.javac.Main -Xlint:all -Werror -cp "$sdk/lib/apksigner.jar" \
    -d "$stage/asset-service-classes" "$asset_src/VerifyNestedApk.java" "$asset_src/InstallIdentity.java" "$asset_src/SignedAssetService.java" "$asset_src/StageAuthoredNative.java"

# The authored fixtures, including negative manifests, each get their own
# complete authenticated exact-member set. Nothing under the asset archive
# directory is ever mounted in a guest process.
mkdir -m 700 "$stage/asset-archives"
unshare -Urn -- python3 -I - "$stage" <<'PY2'
import os
from pathlib import Path
import sys
from zipfile import ZIP_DEFLATED, ZipFile

root = Path(sys.argv[1])
split = root / "asset-split.apk"
base = root / "convert-in/fixture.apk"
with ZipFile(base) as apk, ZipFile(split) as asset_split:
    assert "assets/fixture/signed-split.txt" not in apk.namelist()
    assert asset_split.read("assets/fixture/signed-split.txt") == b"ddb-signed-split-startup-v1\n"
    assert "assets/fixture/palette.rgb" not in asset_split.namelist()

for key, original in (("boot-in", base),
                      ("bi-provider-reject", root / "provider-reject.apk"),
                      ("bi-permission-reject", root / "permission-reject.apk"),
                      ("base-only", base)):
    output = root / "asset-archives" / (key + ".apkm")
    with ZipFile(output, "x", compression=ZIP_DEFLATED) as outer:
        outer.write(original, "base.apk")
        if key != "base-only":
            outer.write(split, "config.assets.apk")
        if (root / "native-split.apk").is_file():
            outer.write(root / "native-split.apk", "config.native.apk")
    os.chmod(output, 0o400)
if (root / "native-split.apk").is_file():
    for key in ("native-absent", "native-mismatch"):
        output = root / "asset-archives" / (key + ".apkm")
        with ZipFile(output, "x", compression=ZIP_DEFLATED) as outer:
            outer.write(base, "base.apk")
            outer.write(split, "config.assets.apk")
            if key == "native-mismatch":
                outer.write(root / "native-mismatch.apk", "config.native.apk")
        os.chmod(output, 0o400)
PY2

if [[ $native_deps == 1 ]]; then
    mkdir -m 700 "$stage/native-stage"
    host_java -cp "$stage/asset-service-classes:$sdk/lib/apksigner.jar" StageAuthoredNative \
        "$asset_reader" "$stage/asset-archives/boot-in.apkm" "$package" "$admitted_lib" "$stage/native-stage" > "$stage/native-deps.txt"
    cat "$stage/native-deps.txt" >&2
    cmp "$stage/native/$admitted_lib" "$stage/native-stage/$admitted_lib"
    cmp "$stage/native/libddb_fixture_helper.so" "$stage/native-stage/libddb_fixture_helper.so"
    cp "$stage/native-stage/$admitted_lib" "$stage/guest-in/libddb_admitted_module.so"
    cp "$stage/native-stage/libddb_fixture_helper.so" "$stage/guest-in/"
    # The staged payload is exact signed bytes; no unsigned or different split
    # can supply a missing dependency. Raw probe uses only authored libraries.
    mkdir -m 700 "$stage/guest-without-helper"
    cp "$stage/guest-in/"* "$stage/guest-without-helper/"
    rm "$stage/guest-without-helper/libddb_fixture_helper.so"
    missing_helper_status=0
    printf '1\n' | bash "$bridge/guest-child.sh" "${guest_args[@]}" "$stage/guest-without-helper" "${bionic_args[@]}" \
        > "$stage/missing-helper.messages" || missing_helper_status=$?
    [[ $missing_helper_status == 5 && ! -s "$stage/missing-helper.messages" ]]
    printf 'Missing signed native helper: Bionic refused entry library (exit 5), no callbacks.\n' >&2
    for native_negative in native-absent native-mismatch; do
        mkdir -m 700 "$stage/rejected-$native_negative"
        if host_java -cp "$stage/asset-service-classes:$sdk/lib/apksigner.jar" StageAuthoredNative \
            "$asset_reader" "$stage/asset-archives/$native_negative.apkm" "$package" "$admitted_lib" \
            "$stage/rejected-$native_negative" > "$stage/$native_negative.out" 2> "$stage/$native_negative.err"; then
            echo 'Invalid signed native member set unexpectedly admitted modules.' >&2
            exit 1
        fi
        [[ -z $(find "$stage/rejected-$native_negative" -mindepth 1 -print -quit) ]]
        if [[ $native_negative == native-absent ]]; then
            grep -F 'nested APK validation or index construction' "$stage/$native_negative.err" >/dev/null
        else
            grep -F 'signed APK package/split identity rejected' "$stage/$native_negative.err" >/dev/null
        fi
        printf 'Rejected authored split set %s before staging any native module.\n' "$native_negative" | tee -a "$stage/native-deps.txt" >&2
    done
    (
        cd "$stage/native-stage"
        sha256sum -- "$admitted_lib" libddb_fixture_helper.so
        readelf -d "$admitted_lib" | grep -F 'Shared library: [libddb_fixture_helper.so]'
        printf 'Real Bionic missing-helper refusal: exit 5, no native callbacks.\n'
    ) >> "$stage/native-deps.txt"
fi

# Neither isolated process can see the APK, original JVM classes or user data.
# The launcher supervises two dedicated inherited asset channels. They do
# not use paths, network sockets, on-disk keys, or the JNI/graphics pipes.
live_boot() {
    local guest_dir="$1" jvm_output="$2"
    shift 2
    local bundle="${boot_bundle:-$stage/asset-archives/${boot_input##*/}.apkm}" mode="${boot_members:-base+split}"
    local -a members=(base.apk)
    if [[ $mode == base+split ]]; then members+=(config.assets.apk)
    elif [[ $mode != base ]]; then return 1; fi
    if [[ $native_deps == 1 ]]; then members+=(config.native.apk); fi
    unshare -Urn -- python3 -I "$source_dir/run-with-signed-assets.py" --broker \
        "$java_bin" -XX:ActiveProcessorCount=1 -Xmx128m -Djava.awt.headless=true -Xverify:all \
        -cp "$stage/asset-service-classes:$sdk/lib/apksigner.jar" SignedAssetService --pipes \
        "$asset_reader" "$bundle" "$package" arm64-v8a "${members[@]}" \
        --supervisor "$stage/native/supervisor" --asset-pipes \
        "$bridge/jvm-child.sh" "$java_home" "$boot_input" "$jvm_output" -Xverify:all -Xcheck:jni \
        -cp /input/compat.jar:/input/guest.jar ddb.runtime.Launcher "$component" /input/libddb_live_jni.so "${java_args[@]}" \
        -- "$bridge/guest-child.sh" "${guest_args[@]}" "$guest_dir" "${bionic_args[@]}" "$@"
}

mkdir -m 700 "$stage/guest-without-library" "$stage/boot-out-negative"
cp "$stage/native/$harness" "$stage/guest-without-library/"
guest_status=0
printf '1\n' | bash "$bridge/guest-child.sh" "${guest_args[@]}" "$stage/guest-without-library" "${bionic_args[@]}" \
    > "$stage/missing-library.messages" || guest_status=$?
[[ $guest_status == 5 && ! -s "$stage/missing-library.messages" ]]
if live_boot "$stage/guest-without-library" "$stage/boot-out-negative" \
        > "$stage/missing-library.commands" 2> "$stage/missing-library.err"; then
    printf 'Missing authored JNI library unexpectedly booted the fixture.\n' >&2
    exit 1
fi
[[ ! -s "$stage/missing-library.commands" ]]
printf 'Missing authored ARM64 JNI library: guest exit 5, no Activity frame.\n' >&2

for negative in provider-reject permission-reject; do
    if boot_input="$stage/bi-$negative" live_boot "$stage/guest-in" "$stage/boot-out-$negative" \
            > "$stage/$negative.commands" 2> "$stage/$negative.stderr"; then
        echo 'Rejected authored startup unexpectedly completed.' >&2
        exit 1
    fi
    [[ ! -s "$stage/$negative.commands" ]]
    if grep -F 'DDB signed framework startup:' "$stage/$negative.stderr" >/dev/null; then
        echo 'Activity received startup after a required policy failed.' >&2
        exit 1
    fi
done
grep -F "required local provider did not initialize: $package.StartupWitness\$EarlyProvider" \
    "$stage/provider-reject.stderr" >/dev/null
grep -F 'launcher lacks local front-door access' "$stage/permission-reject.stderr" >/dev/null
printf 'Signed local provider startup refusal: no Application onCreate or Activity frame.\n' >&2
printf 'Signed inherited application permission refusal: no startup callbacks or Activity frame.\n' >&2

graphics_args=()
if [[ ${#gles_args[@]} -ge 1 ]]; then
    mkdir -m 700 "$stage/guest-without-gles" "$stage/boot-out-bad-draw"
    cp "$stage/guest-in/$harness" "$stage/guest-in/libddb_admitted_module.so" \
        "$stage/guest-in/libEGL.so" "$stage/guest-without-gles/"
    if [[ $audio == true ]]; then cp "$stage/native/libOpenSLES.so" "$stage/guest-without-gles/"; fi
    if [[ $native_deps == 1 ]]; then cp "$stage/guest-in/libddb_fixture_helper.so" "$stage/guest-without-gles/"; fi
    missing_gles_status=0
    printf '1\n' | bash "$bridge/guest-child.sh" "${guest_args[@]}" "$stage/guest-without-gles" "${bionic_args[@]}" \
        > "$stage/missing-gles.messages" || missing_gles_status=$?
    [[ $missing_gles_status == 5 && ! -s "$stage/missing-gles.messages" ]]
    printf 'Missing authored GLES shim: Bionic refused the JNI module (exit 5), no graphics commands.\n' >&2
    if [[ $interaction == true ]]; then
        graphics_args=(--interaction-graphics "$gles/host-child.sh" "$stage/native/host-egl" --interaction "$stage/session-frames")
        if [[ $audio == true ]]; then
            mkdir -m 700 "$stage/guest-without-audio" "$stage/audio-nack"
            cp "$stage/guest-in/$harness" "$stage/guest-in/libddb_admitted_module.so" \
                "$stage/guest-in/libEGL.so" "$stage/guest-in/libGLESv3.so" "$stage/guest-without-audio/"
            if [[ $native_deps == 1 ]]; then cp "$stage/guest-in/libddb_fixture_helper.so" "$stage/guest-without-audio/"; fi
            missing_audio_status=0
            printf '1\n' | bash "$bridge/guest-child.sh" "${guest_args[@]}" "$stage/guest-without-audio" "${bionic_args[@]}" \
                > "$stage/missing-audio.messages" || missing_audio_status=$?
            [[ $missing_audio_status == 5 && ! -s "$stage/missing-audio.messages" ]]
            printf 'Missing authored OpenSL shim: Bionic refused the signed JNI module (exit 5), no output.\n' >&2
            if live_boot "$stage/guest-in" "$stage/audio-nack" --interaction-audio-nack \
                    "$gles/host-child.sh" "$stage/native/host-egl" --interaction "$stage/audio-nack/frames" \
                    > "$stage/audio-nack/commands" 2> "$stage/audio-nack/stderr"; then
                echo 'Rejected native audio unexpectedly completed the session.' >&2
                exit 1
            fi
            [[ ! -s "$stage/audio-nack/commands" && ! -e "$stage/audio-nack/frames" \
                && ! -e "$stage/audio-nack/session-audio.wav" ]]
            grep -F 'native audio packet not accepted' "$stage/audio-nack/stderr" >/dev/null
            printf 'Native audio rejection aborted the signed package session; no committed frame or WAV.\n' >&2
            graphics_args[0]=--interaction-audio
        fi
    else
        if live_boot "$stage/guest-in" "$stage/boot-out-bad-draw" --graphics-bad-draw \
                "$gles/host-child.sh" "$stage/native/host-egl" "$stage/bad-draw.rgba" \
                > "$stage/bad-draw.commands" 2> "$stage/bad-draw.stderr"; then
            echo 'Malformed GLES draw unexpectedly produced a frame.' >&2
            exit 1
        fi
        [[ ! -s "$stage/bad-draw.commands" && ! -e "$stage/bad-draw.rgba" ]]
        grep -F 'unsupported draw arguments' "$stage/bad-draw.stderr" >/dev/null
        printf 'Malformed GLES draw: actual host refused the draw command; no Activity or graphics frame.\n' >&2
        graphics_args=(--graphics "$gles/host-child.sh" "$stage/native/host-egl" "$stage/gles-frame.rgba")
    fi
fi
mkdir -m 700 "$stage/boot-out-no-asset-split"
if boot_bundle="$stage/asset-archives/base-only.apkm" boot_members=base live_boot "$stage/guest-in" \
        "$stage/boot-out-no-asset-split" "${graphics_args[@]}" > "$stage/no-asset-split.commands" 2> "$stage/no-asset-split.stderr"; then
    echo 'Activity unexpectedly started without its signed split-only asset.' >&2
    exit 1
fi
[[ ! -s "$stage/no-asset-split.commands" ]]
grep -F 'signed split asset unavailable during Activity startup' "$stage/no-asset-split.stderr" >/dev/null
printf 'Signed base alone refused the missing split-only Activity asset and emitted no frame.\n' >&2
if ! live_boot "$stage/guest-in" "$stage/boot-out" "${graphics_args[@]}" > "$stage/frame.commands" 2> "$stage/live-jni.txt"; then
    cat "$stage/live-jni.txt" >&2
    exit 1
fi
grep -Fx 'DDB signed startup read the split-only asset; main and worker Looper callbacks completed' \
    "$stage/live-jni.txt" >/dev/null
grep -Fx 'DDB signed framework startup: factory, Application attach, ordered providers, Application onCreate, Activity onCreate with null saved state' \
    "$stage/live-jni.txt" >/dev/null
cat "$stage/live-jni.txt" >&2
unshare -Urn -- "$runtime" render "$stage/frame.commands" "$stage/frame.ppm"
unshare -Urn -- python3 - "$stage/frame.ppm" "$stage/frame.rgba" <<'PY'
from pathlib import Path
import sys
image = Path(sys.argv[1]).read_bytes().removeprefix(b"P6\n32 24\n255\n")
expected = bytes(c for y in range(24) for x in range(32) for c in
                 ((208, 64, 32) if 6 <= x < 20 and 5 <= y < 17 else (17, 34, 51)))
assert image == expected, "managed Activity did not render the exact authored pixel pattern"
rgba = bytes(c for i in range(0, len(image), 3) for c in (*image[i:i+3], 255))
Path(sys.argv[2]).write_bytes(rgba)
PY

mode=managed
if [[ $audio == true ]]; then
    mode=interaction-audio
elif [[ $interaction == true ]]; then
    mode=interaction
elif [[ ${#gles_args[@]} -ge 1 ]]; then
    mode=gles
fi
bash "$source_dir/publish-fixture.sh" "$stage" "$output" "$mode"
printf 'Verified authored APK boot and 32x24 managed frame, Activity: %s\n' "$component"
sha256sum "$output/frame.ppm" "$output/frame.rgba"
