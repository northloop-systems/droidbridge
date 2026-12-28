#!/usr/bin/env bash
# Bounded developer-owned signed APK entrypoint. No generated APK or native fallback.
set -euo pipefail
umask 077
ulimit -c 0
export LC_ALL=C
class_budget=()
native_class_budget=false
relink_budget=()
converter_mode=()
managed_inspect=(unshare -Urn --)
asset_budget=0
asset_inspect=()
asset_broker=()
dynamic_modules=()
inflate_digest=
while [[ ${1:-} == --managed-class-budget=* || ${1:-} == --native-class-budget=* || ${1:-} == --asset-split-budget=* || ${1:-} == --dynamic-module=* ]]; do
    budget=${1#*=}
    case "$1" in
        --dynamic-module=*)
            [[ ${#dynamic_modules[@]} -lt 31 && "$budget" =~ ^lib[A-Za-z0-9_+.-]{1,96}\.so$ && "$budget" != *..* ]] || {
                echo "Invalid or excessive dynamic module selection" >&2; exit 1;
            }
            dynamic_modules+=("$1")
            ;;
        --asset-split-budget=*)
            [[ $asset_budget == 0 && "$budget" =~ ^[1-9][0-9]{0,9}$ ]] && (( budget > 134217728 && budget <= 1879048192 )) || {
                echo 'Invalid explicit asset-only split budget' >&2; exit 1;
            }
            asset_budget=$budget
            asset_inspect=("$1")
            ;;
        *)
            [[ ${#class_budget[@]} == 0 && "$budget" =~ ^[1-9][0-9]{4}$ && $budget -gt 20000 && $budget -le 50000 ]] || {
                echo "Managed class budget must be an integer 20001..50000 and specified only once" >&2; exit 1;
            }
            if [[ $1 == --native-class-budget=* ]]; then
                native_class_budget=true
                class_budget=("--native-class-budget=$budget")
                relink_budget=("--class-budget=$budget")
            else
                class_budget=("--class-budget=$budget")
            fi
            converter_mode=(--large-conversion)
            managed_inspect+=(timeout --kill-after=2s 30s prlimit --as=536870912 --cpu=20 --fsize=134217728 --)
            ;;
    esac
    shift
done
native=false
normal_load=false
general=false
ndk=false
surface=false
surface_interaction=false
persistent_surface=false
native_assets=false
audio=false
threads=false
callbacks=false
combined=false
registry_combined=false
registry_audio=false
registry_surface=false
registry_names=()
dependency_mode=single
ndk_args=()
entry=
abi=
if [[ ${1:-} == --ndk-scalar-v1 || ${1:-} == --ndk-surface-v1 || ${1:-} == --ndk-audio-v1 || ${1:-} == --ndk-combined-v1 ]]; then
    [[ $# -ge 4 ]]
    ndk=true
    profile=$1
    ndk_dir=$(realpath -- "$2")
    registry_manifest="$ndk_dir/${profile#--}.sha256"
    registry_names=(libandroid.so liblog.so)
    if [[ $profile == --ndk-surface-v1 ]]; then
        registry_surface=true
        registry_names+=(libEGL.so libGLESv2.so libGLESv3.so host-egl)
    elif [[ $profile == --ndk-combined-v1 ]]; then
        registry_combined=true
        registry_surface=true
        registry_audio=true
        registry_names+=(libEGL.so libGLESv2.so libGLESv3.so host-egl libOpenSLES.so)
        if [[ -f "$ndk_dir/libmediandk.so" ]]; then registry_names+=(libmediandk.so); fi
    elif [[ $profile == --ndk-audio-v1 ]]; then
        registry_audio=true
        registry_names+=(libOpenSLES.so)
    fi
    [[ -f "$registry_manifest" && ! -L "$registry_manifest" && $(stat -c %s -- "$registry_manifest") -le 640 ]]
    [[ $(wc -l < "$registry_manifest") == "${#registry_names[@]}" ]]
    for registry_library in "${registry_names[@]}"; do
        digest=$(awk -v dep="$registry_library" '$2 == dep && NF == 2 && length($0) == 66 + length(dep) {print $1}' "$registry_manifest")
        [[ "$digest" =~ ^[a-f0-9]{64}$ && -f "$ndk_dir/$registry_library" && ! -L "$ndk_dir/$registry_library" ]]
    done
    [[ "$3" =~ ^[1-9][0-9]{0,8}$ ]]
    ndk_args=("$profile" "--native-budget=$3")
    if [[ -f "$ndk_dir/inflate.sha256" ]]; then
        [[ ! -L "$ndk_dir/inflate.sha256" && $(stat -c %s "$ndk_dir/inflate.sha256") == 74 ]]
        [[ -f "$ndk_dir/libz.so" && ! -L "$ndk_dir/libz.so" ]]
        inflate_digest=$(awk '$2 == "libz.so" && NF == 2 {print $1}' "$ndk_dir/inflate.sha256")
        [[ "$inflate_digest" =~ ^[a-f0-9]{64}$ ]]
        ndk_args+=(--inflate-v1)
    fi
    dependency_mode=dependencies
    shift 3
fi
if [[ ${1:-} == --installed-native || ${1:-} == --installed-native-load || ${1:-} == --installed-general || ${1:-} == --installed-general-surface || ${1:-} == --installed-general-assets || ${1:-} == --installed-general-audio || ${1:-} == --installed-general-threads || ${1:-} == --installed-general-callbacks || ${1:-} == --installed-general-surface-interaction || ${1:-} == --installed-general-surface-persistent || ${1:-} == --installed-general-surface-persistent-interaction || ${1:-} == --installed-general-combined || ${1:-} == --installed-general-combined-persistent || ${1:-} == --installed-general-combined-persistent-interaction || ${1:-} == --installed-general-combined-persistent-callbacks-interaction ]]; then
    if [[ $1 != --installed-native ]]; then normal_load=true; fi
    if [[ $1 != --installed-native && $1 != --installed-native-load ]]; then general=true; fi
    if [[ $1 == --installed-general-surface || $1 == --installed-general-surface-interaction || $1 == --installed-general-surface-persistent || $1 == --installed-general-surface-persistent-interaction ]]; then surface=true; fi
    if [[ $1 == --installed-general-surface-interaction || $1 == --installed-general-surface-persistent-interaction || $1 == --installed-general-combined-persistent-interaction || $1 == --installed-general-combined-persistent-callbacks-interaction ]]; then surface_interaction=true; fi
    if [[ $1 == --installed-general-surface-persistent || $1 == --installed-general-surface-persistent-interaction || $1 == --installed-general-combined-persistent || $1 == --installed-general-combined-persistent-interaction || $1 == --installed-general-combined-persistent-callbacks-interaction ]]; then persistent_surface=true; fi
    if [[ $1 == --installed-general-assets ]]; then native_assets=true; fi
    if [[ $1 == --installed-general-audio ]]; then audio=true; fi
    if [[ $1 == --installed-general-threads ]]; then threads=true; fi
    if [[ $1 == --installed-general-callbacks || $1 == --installed-general-combined-persistent-callbacks-interaction ]]; then callbacks=true; fi
    if [[ $1 == --installed-general-combined || $1 == --installed-general-combined-persistent || $1 == --installed-general-combined-persistent-interaction || $1 == --installed-general-combined-persistent-callbacks-interaction ]]; then combined=true; surface=true; audio=true; native_assets=true; fi
    [[ $# -ge 17 ]] || { echo 'Missing explicit installed-native parameters' >&2; exit 1; }
    native=true
    dependency_mode=dependencies
    entry=$2
    [[ "$entry" =~ ^lib[A-Za-z0-9_]{1,96}\.so$ ]]
    runtime_tools=$(realpath -- "$3")
    guest_args=("$4" "$5" "$6" "$7")
    bionic=$(realpath -- "$8")
    shift 8
    abi=arm64-v8a
fi
if [[ ${#dynamic_modules[@]} -gt 0 && $native != true ]]; then
    echo "Dynamic modules require an installed native profile" >&2; exit 1
fi
if [[ $native_class_budget == true ]]; then
    if [[ $callbacks == true || $native != true || $general != true || ( $combined != true && ( $ndk == true || $surface == true || $native_assets == true || $audio == true || $threads == true ) ) ]]; then
        echo "Native class budget requires explicit scalar installed-general mode without NDK or services, or combined mode" >&2; exit 1
    fi
elif [[ ${#class_budget[@]} != 0 && $native == true ]]; then
    echo "Larger class budget is managed-only" >&2; exit 1
fi
if [[ $callbacks == true && $ndk == true && $combined != true ]]; then echo "Java callback mode requires scalar profile without NDK" >&2; exit 1; fi
if [[ $native_assets == true && $ndk != true ]]; then echo "Native assets require explicit NDK registry" >&2; exit 1; fi
if [[ $registry_combined != "$combined" ]]; then echo "Combined mode requires combined registry" >&2; exit 1; fi
if [[ $registry_audio != "$audio" ]]; then echo "Audio launch requires matching explicit audio registry and mode" >&2; exit 1; fi
if [[ $registry_surface != "$surface" ]]; then echo "Surface launch requires matching explicit Surface registry and mode" >&2; exit 1; fi
if [[ $ndk == true && $native != true ]]; then echo "NDK profile requires explicit installed-native mode" >&2; exit 1; fi
if [[ $# -lt 9 || $# -gt 16 ]]; then
    echo "Usage: $0 [--managed-class-budget=N|--native-class-budget=N] [--asset-split-budget=BYTES] [--dynamic-module=LIBRARY ...] [--ndk-scalar-v1|--ndk-surface-v1|--ndk-audio-v1|--ndk-combined-v1 TRUSTED_NDK_DIR NATIVE_BYTE_BUDGET] [--installed-native|--installed-native-load|--installed-general|--installed-general-surface|--installed-general-assets|--installed-general-audio|--installed-general-threads|--installed-general-callbacks|--installed-general-surface-interaction|--installed-general-surface-persistent|--installed-general-surface-persistent-interaction|--installed-general-combined|--installed-general-combined-persistent|--installed-general-combined-persistent-interaction|--installed-general-combined-persistent-callbacks-interaction ENTRY_BASENAME RUNTIME_TOOLS QEMU CROSS LIBLLVM LLD BIONIC] SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR READER RENDERER EXPECTED_PACKAGE EXPECTED_CERT_SHA256 NEW_OUTPUT_DIR BASE_APK [ASSET_SPLIT_APK ...]" >&2
    exit 1
fi
sdk=$(realpath -- "$1")
platform=$(realpath -- "$2")
translator=$(realpath -- "$3")
reader=$(realpath -- "$4")
renderer=$(realpath -- "$5")
pkg=$6
cert=$7
output=$(realpath -m -- "$(dirname -- "$8")")/$(basename -- "$8")
shift 8
[[ "$pkg" =~ ^[A-Za-z_][A-Za-z_0-9]*(\.[A-Za-z_][A-Za-z_0-9]*)+$ && "$cert" =~ ^[0-9a-f]{64}$ ]]
[[ ! -e "$output" && ! -L "$output" ]]
here=$(cd -- "$(dirname -- "$0")" && pwd)
bridge="$here/../bridge"
java_bin=$(realpath -- "$(command -v java)")
java_home=$(cd -- "$(dirname -- "$java_bin")/.." && pwd)
if [[ $asset_budget != 0 ]]; then
    # Explicit large snapshots use an owned sibling on the output filesystem,
    # not default /tmp, which can be RAM-backed.
    stage=$(mktemp -d -- "$(dirname -- "$output")/.ddb-launch-XXXXXX")
    asset_broker=("${asset_inspect[0]}" "--expected-signer=$cert")
    ndk_args+=("${asset_inspect[0]}")
else
    stage=$(mktemp -d)
fi
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/"{snapshot,convert-in,convert-out,compat,boot-in,boot-out,broker,verified}
pin() {
    echo "$2  $1" | sha256sum -c --status || { echo "DDB tool digest mismatch: $1" >&2; return 1; }
}
pin "$sdk/aapt2" d1096e11aba9c974644369ee3c50d239acac3f3428ffa928e5b9c14dfb7a57de
pin "$sdk/lib/apksigner.jar" 00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7
pin "$sdk/lib64/libc++.so" 71c9f5d2e9d6e3e1875340c20a2f6b750c2c7f54f730f5fb7f1fd1d0877c8d6f
pin "$platform" 4566663c3876e022b4fa4ced8c8697c4ab1688267f090114fd92d027b32e619b
pin "$translator" 19fd457fe30929d6c49f9868a1d3bb19c73bc4b13b76f190bb073dde6d274ed4
host_java() {
    unshare -Urn -- timeout --kill-after=2s 35s "$java_bin" -XX:ActiveProcessorCount=1 -Xmx256m -Djava.awt.headless=true "$@"
}
members=()
paths=()
if [[ $asset_budget != 0 ]]; then
    unshare -Urn -- python3 -I "$here/launch-files.py" snapshot-set "$stage/snapshot" "$asset_budget" "$@"
fi
for apk in "$@"; do
    name=member-${#members[@]}.apk
    copy="$stage/snapshot/$name"
    if [[ $asset_budget == 0 ]]; then
        unshare -Urn -- python3 -I "$here/launch-files.py" snapshot "$apk" "$copy"
    fi
    host_java -jar "$sdk/lib/apksigner.jar" verify --min-sdk-version 24 --verbose --print-certs "$copy" > "$stage/verified/$name"
    # Both modern schemes are required by this deliberately narrow launch path.
    grep -Fxq 'Verified using v2 scheme (APK Signature Scheme v2): true' "$stage/verified/$name"
    grep -Fxq 'Verified using v3 scheme (APK Signature Scheme v3): true' "$stage/verified/$name"
    [[ $(sed -n 's/^Signer #[0-9]* certificate SHA-256 digest: //p' "$stage/verified/$name") == "$cert" ]] || {
        echo "DDB APK signer does not match expected certificate" >&2; exit 1;
    }
    members+=("$name")
    paths+=("$copy")
done
base=${paths[0]}
if [[ $native == true ]]; then
    if [[ $general == true ]]; then
        preflight=apk-general
        if [[ $callbacks == true ]]; then preflight=apk-callbacks; fi
        if [[ $surface == true ]]; then preflight=apk-surface; fi
        if [[ $native_assets == true ]]; then preflight=apk-assets; fi
        if [[ $combined == true ]]; then preflight=apk-combined; fi
        "${managed_inspect[@]}" python3 -I "$here/inspect-managed-input.py" "${class_budget[@]}" "${asset_inspect[@]}" "$preflight" "$stage/classes.txt" "$entry" "$stage/boot-in/native-declarations.txt" "$dependency_mode" "${paths[@]}"
    else
        unshare -Urn -- python3 -I "$here/inspect-managed-input.py" "${asset_inspect[@]}" apk-native "$stage/classes.txt" "$entry" "$stage/boot-in/native-owner.txt" "$dependency_mode" "${paths[@]}"
    fi
else
    "${managed_inspect[@]}" python3 -I "$here/inspect-managed-input.py" "${class_budget[@]}" "${asset_inspect[@]}" apk "$stage/classes.txt" "${paths[@]}"
fi
# Non-code splits: refuse split resources rather than silently ignoring them.
for split in "${paths[@]:1}"; do
    # Some ABI and asset splits have no resource table. aapt2 treats its
    # absence as an error, so distinguish it from an unreadable table.
    table=$(unshare -Urn -- python3 -I - "$split" <<'PY'
import sys
import zipfile
with zipfile.ZipFile(sys.argv[1]) as archive:
    print("present" if "resources.arsc" in archive.namelist() else "absent")
PY
)
    [[ "$table" != absent ]] || continue
    unshare -Urn -- "$sdk/aapt2" dump resources "$split" > "$stage/split-resources"
    if grep -Eq '^[[:space:]]*(resource|type) ' "$stage/split-resources"; then
        echo 'DDB unsupported split resource table' >&2; exit 1
    fi
done
unshare -Urn -- "$sdk/aapt2" dump xmltree "$base" --file AndroidManifest.xml > "$stage/boot-in/AndroidManifest.dump"
unshare -Urn -- "$sdk/aapt2" dump resources "$base" > "$stage/boot-in/resources.dump"
find "$here/api" "$here/../../runtime/android-threading/src" "$here/../../runtime/android-package-assets/src" -name '*.java' | sort > "$stage/api-sources"
host_java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -Xlint:all,-options -Werror -d "$stage/compat" "@$stage/api-sources"
host_java -m jdk.jartool/sun.tools.jar.Main --create --file "$stage/boot-in/compat.jar" -C "$stage/compat" .
cp "$translator" "$stage/convert-in/converter.jar"
cp "$stage/boot-in/compat.jar" "$stage/convert-in/compat.jar"
cp "$base" "$stage/convert-in/base.apk"
bash "$bridge/jvm-child.sh" "${converter_mode[@]}" "$java_home" "$stage/convert-in" "$stage/convert-out" \
    -jar /input/converter.jar /input/base.apk /out/guest.jar --classpath /input/compat.jar --threads 1 >&2
"${managed_inspect[@]}" python3 -I "$here/inspect-managed-input.py" "${class_budget[@]}" jar "$stage/classes.txt" "$stage/convert-out/guest.jar"
if [[ $normal_load == true ]]; then
    "${managed_inspect[@]}" python3 -I "$here/relink-native-load.py" "${relink_budget[@]}" "$stage/convert-out/guest.jar" "$stage/boot-in/guest.jar" >&2
    "${managed_inspect[@]}" python3 -I "$here/inspect-managed-input.py" "${class_budget[@]}" jar "$stage/classes.txt" "$stage/boot-in/guest.jar"
else
    cp "$stage/convert-out/guest.jar" "$stage/boot-in/"
fi
host_java -m jdk.compiler/com.sun.tools.javac.Main -Xlint:all -Werror -cp "$sdk/lib/apksigner.jar" \
    -d "$stage/broker" "$here/../packages/src/"{VerifyNestedApk,InstallIdentity,SignedAssetService,StageInstalledNative}.java
unshare -Urn -- python3 -I - "$stage/snapshot" "$asset_budget" "${members[@]}" <<'PY'
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile
import sys
root = Path(sys.argv[1])
# Signed APKs already have compressed members; a stored wrapper allows
# bounded direct seeks without replaying a huge outer Deflate stream.
with ZipFile(root / "selected.apkm", "x", compression=ZIP_STORED if sys.argv[2] != "0" else ZIP_DEFLATED, allowZip64=False) as bundle:
    for member in sys.argv[3:]:
        bundle.write(root / member, member)
(root / "selected.apkm").chmod(0o400)
PY
# The broker independently checks exact selected signed members' identity before executing Activity.
# Runtime binaries are trusted DDB tools, separately built; module bytes must
# come exclusively from the explicitly selected signed package snapshot.
run_mode=()
if [[ $asset_budget != 0 ]]; then run_mode=(--package-run); fi
# DDB_DISPLAY=WIDTHxHEIGHT sets the display size. DDB_LIVE names the directory
# with the viewer's pipes and removes the frame and time limits.
display_args=()
if [[ -n ${DDB_DISPLAY:-} ]]; then
    [[ $DDB_DISPLAY =~ ^[1-9][0-9]{0,3}x[1-9][0-9]{0,3}$ ]] || { echo "Invalid DDB_DISPLAY" >&2; exit 1; }
    display_args+=("-Dddb.display=$DDB_DISPLAY")
fi
if [[ -n ${DDB_LIVE:-} ]]; then display_args+=(-Dddb.live=true); fi
jvm_args=("$bridge/jvm-child.sh" "${run_mode[@]}" "$java_home" "$stage/boot-in" "$stage/boot-out"
    -Xverify:all -Dddb.dataRoot=/out/data "${display_args[@]}" -cp /input/compat.jar ddb.runtime.InstalledLauncher "$pkg")
if [[ $native == true ]]; then
    mkdir -m 700 "$stage/guest-in"
    host_java -cp "$stage/broker:$sdk/lib/apksigner.jar" StageInstalledNative "${ndk_args[@]}" "${dynamic_modules[@]}" \
        "$reader" "$stage/snapshot/selected.apkm" "$pkg" "$cert" "$entry" "$stage/guest-in" "${members[@]}" > "$stage/native-admission.txt"
    cat "$stage/native-admission.txt" >&2
    # Only exact runtime dependencies reported by trusted signed-graph admission
    # come from the explicitly selected, separately built runtime registry.
    while IFS= read -r dependency; do
        [[ $ndk == true && ( "$dependency" == liblog.so || "$dependency" == libandroid.so ||
            ( "$dependency" == libz.so && -n ${inflate_digest:-} ) ||
            ( "$dependency" == libmediandk.so && $combined == true ) ||
            ( $surface == true && ( "$dependency" == libEGL.so || "$dependency" == libGLESv3.so ) ) ||
            ( $audio == true && "$dependency" == libOpenSLES.so ) ) ]]
        digest=$(awk -v dep="$dependency" '$2 == dep {print $1}' "$registry_manifest")
        if [[ "$dependency" == libz.so ]]; then digest=$inflate_digest; fi
        [[ "$digest" =~ ^[a-f0-9]{64}$ && ! -e "$stage/guest-in/$dependency" && ! -L "$stage/guest-in/$dependency" ]]
        cp -- "$ndk_dir/$dependency" "$stage/guest-in/$dependency"
        pin "$stage/guest-in/$dependency" "$digest"
    done < <(sed -n 's/^DDB runtime dependency: //p' "$stage/native-admission.txt")
    if [[ $surface == true ]]; then
        # Engines such as Unity dlopen GLESv2 instead of linking it directly,
        # so it is not present in DT_NEEDED admission. Stage the exact
        # registry-verified shim where the guest linker searches /fixture.
        digest=$(awk -v dep=libGLESv2.so '$2 == dep && NF == 2 {print $1}' "$registry_manifest")
        [[ "$digest" =~ ^[a-f0-9]{64}$ && ! -e "$stage/guest-in/libGLESv2.so" && ! -L "$stage/guest-in/libGLESv2.so" ]]
        cp -- "$ndk_dir/libGLESv2.so" "$stage/guest-in/libGLESv2.so"
        pin "$stage/guest-in/libGLESv2.so" "$digest"
    fi
    # Unity opens the base APK directly by its conventional path for asset
    # metadata; expose the already-verified snapshot read-only in the sandbox.
    ln -- "$base" "$stage/guest-in/base.apk"
    if [[ $asset_budget != 0 && -n ${DDB_LIVE:-} ]]; then
        printf '%s\n' "$pkg" > "$stage/guest-in/app"
        index=0
        for apk in "$@"; do
            if [[ ${apk##*/} == split_*.apk ]]; then
                ln -- "${paths[index]}" "$stage/guest-in/${apk##*/}"
                printf '%s\n' "${apk##*/}" >> "$stage/guest-in/app"
            fi
            index=$((index + 1))
        done
    fi
    if [[ ${#dynamic_modules[@]} -gt 0 ]]; then
        # Keep the signed basename for later DT_NEEDED and dlopen lookups.
        if [[ "$entry" != libddb_admitted_module.so ]]; then
            ln -- "$stage/guest-in/$entry" "$stage/guest-in/libddb_admitted_module.so"
        fi
        touch "$stage/guest-in/.ddb-dynamic-search"
    elif [[ "$entry" != libddb_admitted_module.so ]]; then
        mv -T -- "$stage/guest-in/$entry" "$stage/guest-in/libddb_admitted_module.so"
    fi
    cp "$runtime_tools/libddb_live_jni.so" "$stage/boot-in/"
    cp "$runtime_tools/bionic_jni_harness" "$stage/guest-in/"
    # Only the exact signed staged module is mounted under the conventional entry name.
    transport=--installed-native
    if [[ $surface == true ]]; then
        transport=--installed-general-surface
        if [[ $persistent_surface == true ]]; then transport=--installed-general-surface-persistent; fi
        if [[ $surface_interaction == true ]]; then jvm_args+=(--installed-general-surface-interaction "$entry"); else jvm_args+=(--installed-general-surface "$entry"); fi

        if [[ $combined == true ]]; then
            transport=--installed-general-combined
            if [[ $persistent_surface == true ]]; then transport=--installed-general-combined-persistent; fi
            if [[ $callbacks == true ]]; then transport=--installed-general-combined-persistent-callbacks; fi
            [[ -f "$stage/guest-in/libOpenSLES.so" ]] || { echo "Combined profile requires admitted audio" >&2; exit 1; }
        fi
        for required in libandroid.so libEGL.so libGLESv3.so; do
            [[ -f "$stage/guest-in/$required" ]] || { echo "Surface profile requires signed dependency graph to request $required" >&2; exit 1; }
        done
        cp -- "$ndk_dir/host-egl" "$stage/host-egl"
        digest=$(awk '$2 == "host-egl" {print $1}' "$registry_manifest")
        pin "$stage/host-egl" "$digest"
        chmod 500 "$stage/host-egl"
    elif [[ $native_assets == true ]]; then
        transport=--installed-general-assets
        jvm_args+=(--installed-general-assets "$entry")
        [[ -f "$stage/guest-in/libandroid.so" ]] || { echo "Native AssetManager profile requires admitted libandroid.so" >&2; exit 1; }
    elif [[ $audio == true ]]; then
        transport=--installed-general-audio
        jvm_args+=(--installed-general "$entry")
        [[ -f "$stage/guest-in/libOpenSLES.so" ]] || { echo "Native audio requires admitted libOpenSLES.so" >&2; exit 1; }
    elif [[ $threads == true ]]; then
        transport=--installed-general-threads
        jvm_args+=(--installed-general "$entry")
    elif [[ $callbacks == true ]]; then
        transport=--installed-general-callbacks
        jvm_args+=(--installed-general "$entry")
    elif [[ $general == true ]]; then
        transport=--installed-general
        jvm_args+=(--installed-general "$entry")
    elif [[ $normal_load == true ]]; then
        jvm_args+=(--installed-native-load "$entry")
    else
        jvm_args+=(--installed-native)
    fi
    supervisor=("$runtime_tools/supervisor" --asset-pipes "$transport" "${jvm_args[@]}"
        -- "$bridge/guest-child.sh" "${guest_args[@]}" "$stage/guest-in" "$bionic")
    if [[ $surface == true ]]; then
        supervisor+=(--installed-graphics "$here/../graphics/installed-host-child.sh" "$stage/host-egl" "$stage/native-frame")
        if [[ $combined == true ]]; then supervisor+=(--installed-audio "$stage/native-audio.wav"); fi
    elif [[ $audio == true ]]; then
        supervisor+=(--installed-audio "$stage/native-audio.wav")
    fi
else
    # Close the unused native peer; only Java inherits its channels.
    supervisor=(bash -c 'exec 5>&- 6>&-; exec "$@"' ddb bash "${jvm_args[@]}")
fi
unshare -Urn -- python3 -I "$here/run-with-signed-assets.py" --broker \
    "$java_bin" -XX:ActiveProcessorCount=1 -Xmx128m -Djava.awt.headless=true -Xverify:all \
    -cp "$stage/broker:$sdk/lib/apksigner.jar" SignedAssetService --pipes "${asset_broker[@]}" \
    "$reader" "$stage/snapshot/selected.apkm" "$pkg" "$abi" "${members[@]}" \
    --supervisor "${supervisor[@]}" > "$stage/frame.commands"
if [[ $combined == true ]]; then
    unshare -Urn -- python3 -I "$here/launch-files.py" publish-combined "$stage" "$output"
    echo "DDB completed admitted Activity with real native assets, Surface and OpenSL capture: $pkg"
elif [[ $surface == true ]]; then
    unshare -Urn -- python3 -I "$here/launch-files.py" publish-surface "$stage" "$output"
    echo "DDB completed admitted Activity and real native Surface EGL frame: $pkg"
else
    unshare -Urn -- "$renderer" render "$stage/frame.commands" "$stage/frame.ppm"
    if [[ $audio == true ]]; then
        unshare -Urn -- python3 -I "$here/launch-files.py" publish-audio "$stage" "$output"
        echo "DDB completed admitted Activity and actual native OpenSL PCM capture: $pkg"
    else
        unshare -Urn -- python3 -I "$here/launch-files.py" publish "$stage" "$output"
        echo "DDB completed admitted managed Activity and bounded software frame: $pkg"
    fi
fi
