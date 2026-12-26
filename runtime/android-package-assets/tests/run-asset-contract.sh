#!/usr/bin/env bash
set -euo pipefail
umask 077
here=$(cd -- "$(dirname -- "$0")" && pwd)
module=$(cd -- "$here/.." && pwd)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
java_bin=$(realpath "$(command -v java)")
args=(-XX:ActiveProcessorCount=1 -Xmx128m -Djava.awt.headless=true)
"$java_bin" "${args[@]}" -m jdk.compiler/com.sun.tools.javac.Main \
    -source 8 -target 8 -Xlint:all,-options -Werror -d "$out/classes" \
    "$module/src/ddb/assets/AssetBackend.java" \
    "$module/src/android/content/res/AssetManager.java" \
    "$here/AssetManagerContractTest.java"
timeout --kill-after=2s 25s "$java_bin" "${args[@]}" -cp "$out/classes" ddb.assets.AssetManagerContractTest
