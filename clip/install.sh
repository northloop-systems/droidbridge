#!/bin/sh
# Installs AmongUsClip for the current user on Arch, Ubuntu and their relatives:
# the few system packages it needs, the program, and "Among Us" in the menu.
# Run it from the folder with the amongusclip program. --uninstall removes it.
set -eu
[ "$(id -u)" != 0 ] || { echo "Run this as yourself, not as root; it asks for sudo when needed." >&2; exit 1; }
[ "$(uname -m)" = x86_64 ] || { echo "AmongUsClip needs a 64-bit Intel or AMD computer." >&2; exit 1; }
if [ "${1:-}" = --uninstall ]; then exec "$HOME/.local/bin/amongusclip" --uninstall; fi
program=$(cd "$(dirname "$0")" && pwd)/amongusclip
[ -f "$program" ] || { echo "The amongusclip program must be next to this script." >&2; exit 1; }

if command -v pacman > /dev/null; then
    set -- bubblewrap ca-certificates libglvnd libpulse libx11 mesa util-linux webkit2gtk-4.1 zenity
    # pacman -T prints only what is missing.
    missing=$(pacman -T "$@" || true)
    # shellcheck disable=SC2086
    [ -z "$missing" ] || sudo pacman -S --needed $missing
elif command -v apt-get > /dev/null; then
    set -- bubblewrap ca-certificates libegl1 libegl-mesa0 libgles2 libpulse0 libwebkit2gtk-4.1-0 libx11-6 pulseaudio-utils util-linux zenity
    missing=
    for package in "$@"; do
        [ "$(dpkg-query -W -f '${db:Status-Status}' "$package" 2> /dev/null)" = installed ] || missing="$missing $package"
    done
    if [ -n "$missing" ]; then
        sudo apt-get update
        # shellcheck disable=SC2086
        sudo apt-get install -y $missing
    fi
else
    echo "Only Arch and Ubuntu are supported so far. Trying anyway." >&2
fi
chmod +x "$program"
exec "$program" --install
