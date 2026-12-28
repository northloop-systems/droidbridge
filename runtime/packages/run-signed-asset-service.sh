#!/usr/bin/env bash
# Authored signed APKs only. No hardware or third-party app execution.
set -euo pipefail
umask 077
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
[ "$#" -eq 3 ] || { echo "Usage: $0 TRUSTED_READER PINNED_BUILD_TOOLS ANDROID_JAR" >&2; exit 2; }
reader=$(realpath -- "$1")
sdk=$(realpath -- "$2")
platform=$(realpath -- "$3")
signer="$sdk/lib/apksigner.jar"
pin() { printf '%s  %s\n' "$2" "$1" | sha256sum -c --status -; }
pin "$sdk/aapt2" d1096e11aba9c974644369ee3c50d239acac3f3428ffa928e5b9c14dfb7a57de
pin "$signer" 00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7
stage=$(mktemp -d /tmp/ddb-asset-fixture.XXXXXXXX)
trap 'rm -rf -- "$stage"' EXIT
mkdir "$stage/classes"
compile_java() {
    java -m jdk.compiler/com.sun.tools.javac.Main -Xlint:all -Werror "$@"
}
compile_java -cp "$signer" -d "$stage/classes" \
    "$here"/src/*.java "$here"/tests/*.java \
    "$root"/runtime/android-package-assets/src/ddb/assets/*.java \
    "$root"/runtime/android-package-assets/src/android/content/res/AssetManager.java
rustc --crate-name ddb_asset_abi --crate-type rlib --edition 2021 -D warnings \
    "$root/compat/assets-abi/src/lib.rs" -o "$stage/libddb_asset_abi.rlib"
case "${DDB_ASSET_INSTALLED_SCOPES:-0}" in
    0) witness=native_pipe_witness.rs ;;
    1) witness=native_scoped_witness.rs ;;
    *) echo 'invalid native asset witness mode' >&2; exit 1 ;;
esac
rustc --edition 2021 -D warnings --extern ddb_asset_abi="$stage/libddb_asset_abi.rlib" \
    "$here/tests/$witness" -o "$stage/native-witness"
unshare -Urn -- python3 -I "$here/tests/signed_asset_service.py" \
    "$stage" "$reader" "$sdk/aapt2" "$signer" "$platform" "$stage/native-witness" "${DDB_ASSET_STREAM_CHARACTERIZE_ONLY:-0}"
