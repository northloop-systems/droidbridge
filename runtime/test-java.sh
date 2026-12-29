#!/usr/bin/env bash
# Tests Android's Java classes on this computer, compiled as for a release. Needs Java 21.
set -euo pipefail
umask 077
cd -- "$(dirname -- "$0")"
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
mapfile -t files < <(find android/api android-threading/src android-package-assets/src \
    android/tests android-threading/tests android-package-assets/tests -name '*.java' | sort)
javac -source 8 -target 8 -Xlint:all,-options -Werror -d "$out/classes" "${files[@]}"
failed=0
for test in ddb.assets.AssetManagerContractTest android.os.ThreadingContractTest ddb.runtime.StorageTest; do
    mkdir "$out/data"
    if timeout --kill-after=2s 25s java -Xverify:all -Xmx128m -Djava.awt.headless=true -Dddb.dataRoot="$out/data" \
        -cp "$out/classes" "$test" > "$out/log" 2>&1; then echo "ok $test"; else cat "$out/log"; echo "FAILED $test"; failed=1; fi
    rm -rf -- "$out/data"
done
exit $failed
