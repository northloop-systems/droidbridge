#!/usr/bin/env bash
# Downloads the pinned tools that a release is built with into target/bootstrap/install.
set -euo pipefail
umask 077
cd "$(dirname "$0")/../.."
root=$PWD
die() { echo "Bootstrap: $*" >&2; exit 1; }
[[ $# == 0 ]] || die "Usage: bash tools/bootstrap/run.sh"
[[ $(uname -sm) == 'Linux x86_64' ]] || die "Requires x86_64 Linux"
export LC_ALL=C TZ=UTC
export JAVA_HOME=${DDB_JDK:-/usr/lib/jvm/java-21-openjdk-amd64}
[[ $JAVA_HOME == /* ]] || die "DDB_JDK must be an absolute JDK directory"
export PATH="$JAVA_HOME/bin:$PATH:/usr/sbin"
unset JAVA_TOOL_OPTIONS JDK_JAVA_OPTIONS _JAVA_OPTIONS RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER
for tool in curl flock tar xz dpkg-deb unzip gzip debugfs unshare bwrap prlimit clang sha256sum stat; do
    command -v "$tool" >/dev/null || die "Missing host tool: $tool"
done
for tool in javac jar; do
    [[ -x $JAVA_HOME/bin/$tool ]] || die "Missing $JAVA_HOME/bin/$tool (set DDB_JDK to OpenJDK 21)"
done
[[ $("$JAVA_HOME/bin/javac" -version) == 'javac 21.'* ]] || die "Requires OpenJDK 21 (set DDB_JDK)"
unshare -Urn -- true || die "Requires unprivileged user and network namespaces"

source tools/bootstrap/cache-safety.sh
prepare_bootstrap_cache "$root"
# Validate every pinned cache member before starting any downloads.
while read -r hash url; do
    file=$(cache_download_path "$url")
    private_cache_file_if_present "$file"
done < <(cat tools/bootstrap/sha256.lock tools/qemu/inputs.lock)
stage=$(mktemp -d "$cache/build.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
source tools/bionic/support.sh

fetch() {
    local hash=$1 url=$2 file
    file=$(cache_download_path "$url")
    private_cache_file_if_present "$file"
    if [[ ! -f $file ]]; then
        echo "Fetching $url"
        curl -q --fail --location --proto '=https' --retry 2 --silent --show-error \
            --connect-timeout 20 --max-time 600 "$url" -o "$stage/download" ||
            { echo "Unavailable dependency: $url" >&2; exit 1; }
        if [[ $url == *'?format=TEXT' ]]; then
            base64 -d "$stage/download" > "$stage/decoded"
            mv "$stage/decoded" "$stage/download"
        fi
        check_sha256 "$stage/download" "$hash"
        private_cache_file_if_present "$file"
        mv -T -- "$stage/download" "$file"
    else
        check_sha256 "$file" "$hash"
    fi
}
mkdir "$stage/inputs" "$stage/qemu"
# fetch_all LIST FOLDER
fetch_all() {
    local hash url file
    while read -r hash url; do
        fetch "$hash" "$url"
        file=$(cache_download_path "$url")
        private_cache_file_if_present "$file"
        ln -- "$file" "$2/${file##*/}"
    done < "$1"
}
fetch_all tools/bootstrap/sha256.lock "$stage/inputs"
fetch_all tools/qemu/inputs.lock "$stage/qemu"

inputs=$stage/inputs
prefix=$stage/install
mkdir "$prefix"
for archive in "$inputs"/*.tar.xz; do
    tar -xJf "$archive" -C "$stage"
    dir=${archive##*/}
    bash "$stage/${dir%.tar.xz}/install.sh" --prefix="$prefix/rust" --disable-ldconfig
done
bash tools/bionic/prepare.sh "$inputs/com.android.runtime-arm64.apex" \
    "$inputs/crtbegin_dynamic.o" "$inputs/crtend_android.o" "$(command -v debugfs)" "$prefix/bionic"
mkdir -p "$prefix/usr/bin"
bash tools/qemu/build.sh "$stage/qemu" "$prefix/usr/bin/qemu-aarch64"
bash tools/qemu/check.sh "$prefix/rust/bin/rustc" "$prefix/rust/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
    "$prefix/usr/bin/qemu-aarch64" "$prefix/bionic"

mkdir "$stage/source" "$stage/classes"
tar -xzf "$inputs/6041373e6403cf4f742fd3198b8328c1bcc53b9b" --strip-components=1 -C "$stage/source"
(
    cd "$stage/source"
    find src/main/java -name '*.java' | sort > ../sources
    javac -encoding UTF-8 -proc:none -d ../classes @../sources
    cp -r src/main/resources/. ../classes/
    # Normalize jar's vendor-dependent manifest to the reference build.
    echo 'Created-By: 21.0.13.1 (Debian)' > ../manifest
    jar --create --file "$prefix/dex2jvm.jar" --manifest ../manifest \
        --main-class io.github.kksimp.dex2jvm.Main --date=2026-01-01T00:00:00Z -C ../classes .
)
check_sha256 "$prefix/dex2jvm.jar" 19fd457fe30929d6c49f9868a1d3bb19c73bc4b13b76f190bb073dde6d274ed4

if [[ -e $cache/install || -L $cache/install ]]; then
    private_cache_directory "$cache/install"
    mv -T -- "$cache/install" "$stage/old"
fi
mv -T -- "$prefix" "$cache/install"
echo "Installed the tools in $cache/install"
