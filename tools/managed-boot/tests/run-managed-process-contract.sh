#!/usr/bin/env bash
set -euo pipefail
umask 077
root="$(cd -- "$(dirname -- "$0")/../../.." && pwd)"
src="$root/tools/managed-boot"
stage="$(mktemp -d)"
trap 'rm -rf -- "$stage"' EXIT
find "$src/api" "$root/runtime/android-threading/src" "$root/runtime/android-package-assets/src" -name '*.java' | sort > "$stage/sources"
java_cmd=("${JAVA_HOME:+$JAVA_HOME/bin/}java" -XX:ActiveProcessorCount=1 -Xmx96m -Djava.awt.headless=true -Xverify:all)
unshare -Urn -- timeout --kill-after=2s 20s "${java_cmd[@]}" -m jdk.compiler/com.sun.tools.javac.Main \
  -source 8 -target 8 -Xlint:all,-options -Werror -d "$stage/classes" \
  "@$stage/sources" "$src/tests/ManagedProcessTest.java"
for mode in success provider missing callback result-close; do
    unshare -Urn -- timeout --kill-after=2s 8s "${java_cmd[@]}" -cp "$stage/classes" ddb.runtime.ManagedProcessTest "$mode"
done
