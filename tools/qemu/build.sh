#!/usr/bin/env bash
# Builds bin/qemu-aarch64 from Debian's source code and faster.patch, with Debian's
# compiler and libraries. The same input always gives the same file.
set -euo pipefail
umask 022
[[ $# == 2 ]] || { echo "Usage: $0 FOLDER_WITH_DOWNLOADS NEW_FILE" >&2; exit 1; }
here=$(cd -- "$(dirname -- "$0")" && pwd)
source "$here/../bionic/support.sh"
inputs=$(realpath -- "$1") out=$(realpath -m -- "$2")
work=$(mktemp -d "$(dirname -- "$out")/qemu.XXXXXXXX")
trap 'rm -rf -- "${work:?}"' EXIT
mkdir "$work"/{debian,source,build}

# A small Debian. Its packages' own set-up steps do not run.
while read -r hash url; do
    file=$inputs/${url##*/}
    check_sha256 "$file" "$hash"
    [[ $file != *.deb ]] || dpkg-deb --fsys-tarfile "$file" | tar -x -C "$work/debian" --no-same-owner
done < "$here/inputs.lock"
debian=$work/debian
mkdir -p "$debian"/{mnt,srv,dev,proc,tmp,etc/ssl/certs}
for link in sh=bash awk=gawk cc=gcc-14 gcc=gcc-14 cpp=cpp-14; do ln -sf "${link#*=}" "$debian/usr/bin/${link%=*}"; done
cat "$debian"/usr/share/ca-certificates/mozilla/*.crt > "$debian/etc/ssl/certs/ca-certificates.crt"

tar -xJf "$inputs"/qemu_*.orig.tar.xz -C "$work/source" --strip-components=1
tar -xJf "$inputs"/qemu_*.debian.tar.xz -C "$work/source"
cp -- "$here/faster.patch" "$work/source/debian/patches/"
echo faster.patch >> "$work/source/debian/patches/series"

# Without the internet, and with the same paths on every computer.
bwrap --unshare-all --die-with-parent --clearenv --ro-bind "$debian" / --dev /dev --proc /proc --tmpfs /tmp \
    --bind "$work/source" /mnt --bind "$work/build" /srv --chdir /srv \
    --setenv PATH /usr/bin:/usr/sbin --setenv HOME /tmp --setenv LANG C.UTF-8 --setenv PYTHONHASHSEED 0 --setenv SOURCE_DATE_EPOCH 1767052800 \
    --setenv AR gcc-ar-14 --setenv RANLIB gcc-ranlib-14 --setenv NM gcc-nm-14 \
    bash -euc '
        while read -r name; do [[ -z $name || $name == \#* ]] || patch -s -d /mnt -p1 < "/mnt/debian/patches/$name"; done < /mnt/debian/patches/series
        /mnt/configure --target-list=aarch64-linux-user --static --disable-system --disable-tools --disable-docs \
            --disable-plugins --disable-capstone --disable-download --disable-install-blobs --disable-debug-info \
            --disable-werror --disable-stack-protector -Doptimization=3 -Db_lto=true --extra-cflags=-frandom-seed=1
        ninja -j8 qemu-aarch64 tests/fp/fp-test
        strip qemu-aarch64
        # Its arithmetic must give what the standard says. "x": as after inexact results, when it uses the fast way.
        for flags in "" "-f x"; do tests/fp/fp-test -s -q -r all $flags f32_{add,sub,mul,div} f64_{add,sub,mul,div}; done
    ' > "$work/log" 2>&1 || { tail -n 40 "$work/log" >&2; exit 1; }
mv -- "$work/build/qemu-aarch64" "$out"
