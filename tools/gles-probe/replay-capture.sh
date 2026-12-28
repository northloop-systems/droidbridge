#!/usr/bin/env bash
# Replay an offline diagnostic GLES capture with a CPU-only, isolated Mesa context.
set -euo pipefail
[[ $# == 2 || ( $# == 3 && $3 =~ ^[1-9][0-9]{0,4}$ ) ]] || { echo "Usage: $0 LOG NEW_OUTPUT.ppm [DRAW]" >&2; exit 2; }
source_dir=$(cd "$(dirname "$0")" && pwd)
input=$(realpath "$1")
width=${DDB_REPLAY_WIDTH:-64}
height=${DDB_REPLAY_HEIGHT:-64}
[[ $width =~ ^[1-9][0-9]{0,3}$ && $height =~ ^[1-9][0-9]{0,3}$ ]] || exit 2
[[ -f "$input" && ! -e "$2" && ! -L "$2" ]] || exit 1
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/out"
g++ -std=c++17 -O2 "$source_dir/replay.cpp" -o "$work/replay" -lEGL -lGLESv2 -lX11
# Scene captures carry hundreds of MiB of textures.
timeout -k 2s 90s prlimit --cpu=80 --as=6442450944 --fsize=16777216 --core=0 -- \
    bwrap --unshare-all --new-session --die-with-parent --clearenv \
    --setenv HOME /tmp --setenv EGL_PLATFORM surfaceless \
    --setenv LIBGL_ALWAYS_SOFTWARE true --setenv GALLIUM_DRIVER llvmpipe \
    --setenv LP_NUM_THREADS 1 --setenv MESA_SHADER_CACHE_DISABLE true \
    --ro-bind /lib /lib --ro-bind /lib64 /lib64 \
    --ro-bind /usr/share/glvnd/egl_vendor.d/50_mesa.json /usr/share/glvnd/egl_vendor.d/50_mesa.json \
    --ro-bind "$work/replay" /replay --ro-bind "$input" /capture \
    --bind "$work/out" /out --proc /proc --dev /dev --tmpfs /tmp \
    /replay /capture /out/frame.ppm "$width" "$height" "${3:-0}"
[[ -f "$work/out/frame.ppm" && ! -L "$work/out/frame.ppm" ]]
(set -C; cat "$work/out/frame.ppm" > "$2")
