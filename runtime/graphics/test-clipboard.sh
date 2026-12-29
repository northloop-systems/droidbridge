#!/usr/bin/env bash
# Tests the window's clipboard on an invisible screen. Needs g++ and Xvfb.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf -- "$work"' EXIT
g++ -std=c++17 -O1 -Wall -Wextra -Werror "$here/clipboard-test.cpp" -o "$work/test" -lX11 & test=$!
g++ -std=c++17 -O1 "$here/replay.cpp" -o "$work/viewer" -lEGL -lGLESv2 -lX11
wait $test
# Xvfb picks a free screen, and says which.
mkfifo "$work/screen"
Xvfb -displayfd 3 -screen 0 320x240x24 -nolisten tcp 3> "$work/screen" 2> /dev/null &
read -r screen < "$work/screen"
env -u XAUTHORITY -u WAYLAND_DISPLAY -u DDB_HIDDEN DISPLAY=":$screen" timeout 60 "$work/test" "$work/viewer" "$work/live"
