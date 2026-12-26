#!/usr/bin/env bash
set -euo pipefail
umask 077
here=$(cd -- "$(dirname -- "$0")" && pwd)
module=$(cd -- "$here/.." && pwd)
root=$(cd -- "$module/../.." && pwd)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
java_bin=$(realpath "$(command -v java)")
java_args=(-XX:ActiveProcessorCount=1 -Xmx128m -Djava.awt.headless=true)
"$java_bin" "${java_args[@]}" -m jdk.compiler/com.sun.tools.javac.Main \
  -source 8 -target 8 -Xlint:all,-options -Werror -d "$out/classes" \
  "$root/tools/managed-boot/api/android/os/Bundle.java" \
  "$module"/src/android/os/*.java "$here/ThreadingContractTest.java"
for ((i=1; i<=${DDB_THREADING_REPEAT:-1}; i++)); do
    timeout --kill-after=2s 25s "$java_bin" "${java_args[@]}" \
      -cp "$out/classes" android.os.ThreadingContractTest
done
