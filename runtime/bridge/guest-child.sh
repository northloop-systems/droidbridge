#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 5 && $# != 6 ]]; then exit 1; fi
qemu=$(realpath "$1")
cross=$(realpath "$2")
llvm=$(realpath "$3")
lld=$(realpath "$4")
fixture=$(realpath "$5")
tools=$(cd -- "$(dirname -- "$0")/../../tools" && pwd)
source "$tools/translation-probe/fixture-support.sh"
verify_qemu_probe_inputs
if [[ $# == 6 ]]; then
    source "$tools/bionic-probe/runtime-support.sh"
    bionic=$(realpath -- "$6")
    verify_bionic_fixture "$bionic"
    sandboxed_bionic "$fixture" bionic_jni_harness "$bionic"
else
    sandboxed_qemu "$fixture" linux_jni_harness
fi
