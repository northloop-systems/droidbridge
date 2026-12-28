#!/bin/sh
# Installs AmongUsClip for the current user on Arch, Ubuntu and their relatives:
# the few system packages it needs, the program, and "Among Us" in the menu.
#   curl -fsSL ADDRESS/install.sh | sh
#   curl -fsSL ADDRESS/install.sh | sh -s -- --uninstall
# As a file next to the amongusclip program, it installs that one instead.
set -eu

fail() { echo "$1" >&2; exit 1; }
# fetch FILE TARGET CURL_OPTION: a file of the latest release.
fetch() {
    command -v curl > /dev/null || fail "Please install curl."
    curl -fL "$3" -o "$2" "$releases/$1" 2> "$folder/problem" && return
    # While the repository is private, GitHub's own program can fetch it for its members.
    [ -z "${AMONGUSCLIP_RELEASES:-}" ] && command -v gh > /dev/null && gh release download --clobber -R northloop-systems/amongusclip -p "$1" -O "$2" < /dev/null && return
    cat "$folder/problem" >&2
    return 1
}

# Everything is in functions, so a download that stops halfway does nothing.
packages() {
    if command -v pacman > /dev/null; then
        set -- bubblewrap ca-certificates libglvnd libpulse libx11 mesa util-linux webkit2gtk-4.1 zenity
        # pacman -T prints only what is missing.
        missing=$(pacman -T "$@" || true)
        # The question is for the user; standard input can be this script.
        # shellcheck disable=SC2086,SC2024
        [ -z "$missing" ] || sudo pacman -S --needed $missing < /dev/tty
    elif command -v apt-get > /dev/null; then
        set -- bubblewrap ca-certificates libegl1 libegl-mesa0 libgles2 libpulse0 libwebkit2gtk-4.1-0 libx11-6 pulseaudio-utils util-linux zenity
        missing=
        for package in "$@"; do
            # With Steam, some are there twice: for 64-bit and 32-bit programs.
            dpkg-query -W -f '${db:Status-Status} ${Architecture}\n' "$package" 2> /dev/null | grep -qxE 'installed (amd64|all)' || missing="$missing $package"
        done
        if [ -n "$missing" ]; then
            sudo apt-get update < /dev/null
            # shellcheck disable=SC2086
            sudo apt-get install -y $missing < /dev/null
        fi
    else
        echo "Only Arch and Ubuntu are supported so far. Trying anyway." >&2
    fi
}

main() {
    [ "$(id -u)" != 0 ] || fail "Run this as yourself, not as root; it asks for sudo when needed."
    [ "$(uname -m)" = x86_64 ] || fail "AmongUsClip needs a 64-bit Intel or AMD computer."
    if [ "${1:-}" = --uninstall ]; then exec "$HOME/.local/bin/amongusclip" --uninstall; fi
    releases=${AMONGUSCLIP_RELEASES:-https://github.com/northloop-systems/amongusclip/releases/latest/download}
    folder=$(mktemp -d)
    trap 'rm -rf -- "${folder:?}"' EXIT
    trap 'exit 1' INT TERM HUP
    program=$folder/amongusclip
    beside=
    case $0 in *install.sh) beside=$(cd "$(dirname "$0")" && pwd)/amongusclip ;; esac
    if [ -n "$beside" ] && [ -f "$beside" ]; then
        cp "$beside" "$program"
    else
        echo "Downloading AmongUsClip"
        fetch amongusclip.json "$folder/release.json" -sS || fail "No AmongUsClip release could be downloaded."
        fetch amongusclip "$program" -sS || fail "The download failed. Please try again."
        sum=$(sed -n 's/.*"sha256":"\([0-9a-f]*\)".*/\1/p' "$folder/release.json")
        echo "$sum  $program" | sha256sum -c --status || fail "The download is damaged. Please try again."
    fi
    packages
    chmod +x "$program"
    "$program" --install < /dev/null
}

main "$@"
