#!/usr/bin/env bash
# Runs check.c in QEMU, with the processor and options that DroidBridge uses.
set -euo pipefail
[[ $# == 4 ]] || { echo "Usage: $0 RUSTC LLD QEMU BIONIC" >&2; exit 1; }
here=$(cd -- "$(dirname -- "$0")" && pwd)
source "$here/../bionic/support.sh"
use_rust "$1" "$2"
use_bionic "$4"
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
offline clang --target=aarch64-linux-android -ffreestanding -fPIC -O2 -Wall -Werror -c "$here/check.c" -o "$work/check.o"
mkdir "$work/program"
link_program "$work/program/check" "$work/check.o"
run_program "$(realpath -- "$3")" "$work/program" check
