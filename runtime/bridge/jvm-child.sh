#!/usr/bin/env bash
set -euo pipefail
wall=35s
address=1073741824
cpu=20
heap=160m
output_limit=()
# Only the trusted translated-class conversion path asks for this bounded
# profile. Runtime JVM invocations continue using the smaller defaults.
if [[ ${1:-} == --large-conversion ]]; then
    shift
    wall=120s
    address=2147483648
    cpu=90
    heap=512m
    output_limit=(--fsize=134217728)
elif [[ ${1:-} == --package-run ]]; then
    # A split package loads whole scenes, so allow it a longer session.
    shift
    wall=240s
    cpu=120
    # A live session ends when its window closes.
    if [[ -n ${DDB_LIVE:-} ]]; then wall=0 cpu=unlimited; fi
fi
if [[ $# -lt 4 ]]; then exit 1; fi
java_home=$(realpath "$1")
input=$(realpath "$2")
output=$(realpath "$3")
shift 3
unshare -Urn -- timeout --kill-after=2s "$wall" prlimit --as="$address" --cpu="$cpu" --nofile=128 "${output_limit[@]}" -- \
    bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
    --ro-bind "$java_home" /jdk --ro-bind /lib /lib --ro-bind /lib64 /lib64 \
    --ro-bind-try /etc/java-21-openjdk /etc/java-21-openjdk \
    --ro-bind "$input" /input --bind "$output" /out \
    --proc /proc --dev /dev --size 16777216 --tmpfs /tmp --chdir /out \
    /jdk/bin/java -XX:ActiveProcessorCount=1 -Xmx"$heap" -Xms32m -Xss256k \
    -XX:+UseSerialGC -XX:-UsePerfData -XX:+DisableAttachMechanism \
    -XX:CompressedClassSpaceSize=32m -XX:MaxMetaspaceSize=64m -XX:ReservedCodeCacheSize=24m \
    -Djava.awt.headless=true -Djava.io.tmpdir=/tmp -Duser.timezone=UTC "$@"
