#!/usr/bin/env bash
set -euo pipefail
if [[ $# -lt 4 ]]; then exit 1; fi
java_home=$(realpath "$1")
input=$(realpath "$2")
output=$(realpath "$3")
shift 3
unshare -Urn -- timeout --kill-after=2s 35s prlimit --as=1073741824 --cpu=20 --nofile=128 -- \
    bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
    --ro-bind "$java_home" /jdk --ro-bind /lib /lib --ro-bind /lib64 /lib64 \
    --ro-bind-try /etc/java-21-openjdk /etc/java-21-openjdk \
    --ro-bind "$input" /input --bind "$output" /out \
    --proc /proc --dev /dev --size 16777216 --tmpfs /tmp --chdir /out \
    /jdk/bin/java -XX:ActiveProcessorCount=1 -Xmx160m -Xms32m -Xss256k \
    -XX:+UseSerialGC -XX:-UsePerfData -XX:+DisableAttachMechanism \
    -XX:CompressedClassSpaceSize=32m -XX:MaxMetaspaceSize=64m -XX:ReservedCodeCacheSize=24m \
    -Djava.awt.headless=true -Djava.io.tmpdir=/tmp -Duser.timezone=UTC "$@"
