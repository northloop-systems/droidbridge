#!/usr/bin/env bash
set -euo pipefail
[[ $# == 4 ]] || exit 1
executable=$(realpath -- "$1")
shift
[[ $1 =~ ^[1-9][0-9]{0,9}$ && $2 =~ ^[1-9][0-9]{0,2}$ && $3 =~ ^[1-9][0-9]{0,2}$ ]] || exit 1
(( $1 <= 2147483647 && $2 <= 128 && $3 <= 128 )) || exit 1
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
  --size 16777216 --tmpfs /tmp --chdir /fixture /fixture/host-egl --installed-window "$@"
