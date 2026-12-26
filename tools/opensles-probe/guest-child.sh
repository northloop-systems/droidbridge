#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
if [[ $# != 6 ]]; then exit 1; fi
qemu=$(realpath -- "$1")
cross=$(realpath -- "$2")
llvm=$(realpath -- "$3")
lld=$(realpath -- "$4")
bionic=$(realpath -- "$5")
fixture=$(realpath -- "$6")
tools=$(cd -- "$(dirname -- "$0")/.." && pwd)
source "$tools/translation-probe/fixture-support.sh"
source "$tools/bionic-probe/runtime-support.sh"
verify_qemu_probe_inputs
verify_bionic_fixture "$bionic"
# Fixed authored audio executable only. Same bounded Bionic namespace as other
# fixtures; no audio device, machine files, game assets, display or network.
exec unshare -Urn -- timeout --kill-after=2s 15s \
  prlimit --as=10737418240 --data=268435456 --cpu=10 --nofile=128 --core=0 -- \
  bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
  --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
  --setenv ANDROID_ROOT /system --setenv ANDROID_DATA /data \
  --setenv LD_LIBRARY_PATH /apex/com.android.runtime/lib64/bionic \
  --ro-bind "$qemu" /qemu-aarch64 \
  --ro-bind "$bionic/bin/linker64" /apex/com.android.runtime/bin/linker64 \
  --ro-bind "$bionic/lib64/bionic/libc.so" /apex/com.android.runtime/lib64/bionic/libc.so \
  --ro-bind "$bionic/lib64/bionic/libdl.so" /apex/com.android.runtime/lib64/bionic/libdl.so \
  --symlink /apex/com.android.runtime/bin/linker64 /system/bin/linker64 \
  --ro-bind "$fixture" /fixture --dir /data --proc /proc --dev /dev \
  --size 16777216 --tmpfs /tmp --chdir /fixture \
  /qemu-aarch64 -L / -s 1048576 /fixture/bionic_audio_harness
