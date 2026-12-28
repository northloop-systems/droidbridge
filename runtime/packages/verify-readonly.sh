#!/usr/bin/env bash
# No installation, execution, user home access, or expanded payload files.
set -euo pipefail
umask 077
ulimit -c 0
if [[ $# -lt 5 || $# -gt 12 ]]; then
    echo "Usage: $0 TRUSTED_DDB_READER PINNED_APKSIGNER_JAR LOCAL_BUNDLE EXPECTED_BUNDLE_SHA256 MEMBER [MEMBER...]" >&2
    exit 1
fi
reader=$(realpath -- "$1")
signer=$(realpath -- "$2")
bundle=$(realpath -- "$3")
expected_sha=$4
shift 4
[[ $expected_sha =~ ^[0-9a-f]{64}$ ]]
[[ -f $reader && -x $reader && -f $signer && -f $bundle ]]
printf '00ef9948f843fe395d2440ae3ef41405b8040a6d5d46493bd1902ac0ee6deae7  %s\n' "$signer" | sha256sum -c --status -
printf '%s  %s\n' "$expected_sha" "$bundle" | sha256sum -c --status -
if (( $(df -B1 --output=avail "${TMPDIR:-/tmp}" | tail -1) < 2147483648 )); then
    echo 'Insufficient free disk reserve before read-only APK verification.' >&2
    exit 1
fi
jbin=$(realpath -- "$(command -v java)")
jhome=$(cd -- "$(dirname -- "$jbin")/.." && pwd)
src=$(cd -- "$(dirname -- "$0")" && pwd)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
unshare -Urn -- timeout --kill-after=2s 22s "$jbin" -XX:ActiveProcessorCount=1 -Xmx96m \
    -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -Xlint:all,-options -Werror \
    -d "$stage" -cp "$signer" "$src/src/VerifyNestedApk.java" "$src/src/InstallIdentity.java"
unshare -Urn -- timeout --kill-after=3s 115s prlimit --as=1610612736 --cpu=62 --nofile=64 --core=0 -- \
    bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
    --ro-bind "$jhome" /jdk --ro-bind /lib /lib --ro-bind /lib64 /lib64 \
    --ro-bind-try /etc/java-21-openjdk /etc/java-21-openjdk \
    --ro-bind "$reader" /reader --ro-bind "$signer" /apksig.jar \
    --ro-bind "$bundle" /bundle --ro-bind "$stage" /classes \
    --proc /proc --dev /dev --size 16777216 --tmpfs /tmp --chdir /tmp \
    /jdk/bin/java -XX:ActiveProcessorCount=1 -Xmx256m -Xms32m -Xss256k \
    -XX:+UseSerialGC -XX:-UsePerfData -XX:+DisableAttachMechanism \
    -XX:CompressedClassSpaceSize=32m -XX:MaxMetaspaceSize=96m -XX:ReservedCodeCacheSize=32m \
    -Djava.awt.headless=true -Djava.io.tmpdir=/tmp -Xverify:all -cp /classes:/apksig.jar VerifyNestedApk /reader /bundle "$@"
# The package view and signer read the approved exact original, not a replacement.
printf '%s  %s\n' "$expected_sha" "$bundle" | sha256sum -c --status -
