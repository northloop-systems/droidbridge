#!/usr/bin/env bash
# Tests the Java classes on this computer: Android's, compiled as for a release, those that check
# the APKs, and those that complete Android's. Needs Java 21, and Google's apksig as DDB_APKSIG. An argument picks tests by name.
set -euo pipefail
umask 077
here=$(dirname -- "$(realpath -- "$0")")
apksig=$(realpath -- "${DDB_APKSIG:-$here/../target/apksig-8.7.3.jar}")
cd -- "$here"
[[ -f $apksig ]] || { echo "DDB_APKSIG must be the file that tools/runtime-release downloads" >&2; exit 1; }
[[ -v DDB_READER ]] || { cargo build -q --locked --bin ddb-nested-apk-reader --manifest-path ../Cargo.toml; DDB_READER=$(realpath ../target/debug/ddb-nested-apk-reader); }
# Not in /tmp, which may be memory.
out=$(mktemp -d "$(realpath ../target)/java-tests.XXXXXX")
trap 'chmod -R u+rwX -- "$out"; rm -rf -- "$out"' EXIT
sources() { find "$@" -name '*.java' | sort; }
compile() { local to=$1 path=$2; shift 2; javac -Xlint:all,-options,-serial,-this-escape,-try -Werror -d "$out/$to" -cp "$path" "$@"; }

mkdir -p "$out"/data/{android,packages,api}
compile testing "$out" $(sources testing)
compile android "$out" -source 8 -target 8 $(sources android/src) & one=$!
compile packages "$apksig" $(sources packages/src) & two=$!
# This one uses the part of Java that reads and writes class files.
asm=(--add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED --add-exports java.base/jdk.internal.org.objectweb.asm.tree=ALL-UNNAMED)
compile api "$out" "${asm[@]}" $(sources api/src) & three=$!
wait $three; wait $two; wait $one
compile android-tests "$out/android:$out/testing" -Xlint:-deprecation $(sources android/tests) & one=$!
compile packages-tests "$out/packages:$out/testing:$apksig" $(sources packages/tests) & two=$!
compile api-tests "$out/api:$out/testing" "${asm[@]}" $(sources api/tests) & three=$!
wait $three; wait $two; wait $one

run() {
    local name=$1; shift
    # shellcheck disable=SC2086
    java ${DDB_JAVA_OPTIONS:-} -Xmx256m -Djava.awt.headless=true -Dddb.filter="$filter" -Dddb.testData="$out/data/$name" -Dddb.reader="$DDB_READER" -Dddb.classes="$(IFS=:; echo "$out/$name-tests:$out/$name:$out/testing:$*")" \
        -cp "$out/testing" ddb.testing.RunTests "$out/$name-tests" "$out/$name" "$out/testing" "$@" > "$out/$name.log" 2>&1
}
filter=${1:-}
run android & one=$!
run packages "$apksig" & two=$!
DDB_JAVA_OPTIONS="${DDB_JAVA_OPTIONS:-} ${asm[*]}" run api & three=$!
failed=0
wait $one && tail -n 1 "$out/android.log" || { failed=1; cat "$out/android.log"; }
wait $two && tail -n 1 "$out/packages.log" || { failed=1; cat "$out/packages.log"; }
wait $three && tail -n 1 "$out/api.log" || { failed=1; cat "$out/api.log"; }
exit $failed
