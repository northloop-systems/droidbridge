#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 1 && $# != 2 ]]; then exit 1; fi
executable=$(realpath -- "$1")
shift
if [[ $# == 1 && $1 != --interaction ]]; then exit 1; fi
ulimit -c 0
unshare -Urn -- timeout --kill-after=2s 15s \
  prlimit --as=1610612736 --data=536870912 --cpu=10 --nofile=128 --core=0 -- \
  bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
  --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
  --setenv EGL_PLATFORM surfaceless --setenv LIBGL_ALWAYS_SOFTWARE true \
  --setenv GALLIUM_DRIVER llvmpipe --setenv LP_NUM_THREADS 1 --setenv MESA_SHADER_CACHE_DISABLE true \
  --ro-bind /lib /lib --ro-bind /lib64 /lib64 \
  --ro-bind /usr/share/glvnd/egl_vendor.d /usr/share/glvnd/egl_vendor.d \
  --ro-bind "$executable" /fixture/host-egl --proc /proc --dev /dev \
  --size 16777216 --tmpfs /tmp --chdir /fixture /fixture/host-egl "$@"
