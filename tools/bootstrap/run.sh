#!/usr/bin/env bash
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
for tool in curl flock tar xz dpkg-deb unzip gzip debugfs readelf python3 cc bwrap unshare prlimit sha256sum stat; do
    command -v "$tool" >/dev/null || die "Missing host tool: $tool"
done
for tool in java javac jar keytool; do
    [[ -x $JAVA_HOME/bin/$tool ]] || die "Missing $JAVA_HOME/bin/$tool (set DDB_JDK to OpenJDK 21)"
done
[[ $("$JAVA_HOME/bin/javac" -version) == 'javac 21.'* ]] || die "Requires OpenJDK 21 (set DDB_JDK)"
python3 -c 'import ctypes; ctypes.CDLL("libEGL.so.1"); ctypes.CDLL("libGLESv2.so.2")' ||
    die "Requires EGL and GLES with Mesa software rendering"
unshare -Urn -- bwrap --unshare-user --ro-bind / / true ||
    die "Requires working user and network namespaces with bubblewrap"

source tools/bootstrap/cache-safety.sh
prepare_bootstrap_cache "$root"
# Validate every pinned cache member before starting any downloads.
while read -r hash url; do
    file=$(cache_download_path "$url")
    private_cache_file_if_present "$file"
done < tools/bootstrap/sha256.lock
stage=$(mktemp -d "$cache/build.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
source tools/translation-probe/fixture-support.sh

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
mkdir "$stage/inputs"
while read -r hash url; do
    fetch "$hash" "$url"
    file=$(cache_download_path "$url")
    private_cache_file_if_present "$file"
    ln -- "$file" "$stage/inputs/${file##*/}"
done < tools/bootstrap/sha256.lock

inputs=$stage/inputs
prefix=$stage/install
mkdir "$prefix"
for archive in "$inputs"/*.tar.xz; do
    tar -xJf "$archive" -C "$stage"
    dir=${archive##*/}
    bash "$stage/${dir%.tar.xz}/install.sh" --prefix="$prefix/rust" --disable-ldconfig
done
for package in "$inputs"/*.deb; do
    dpkg-deb -x "$package" "$prefix"
done
for archive in "$inputs"/*.zip; do
    unzip -q "$archive" -d "$prefix"
done
bash tools/bionic-probe/prepare-fixture-root.sh "$inputs/com.android.runtime-arm64.apex" \
    "$inputs/crtbegin_dynamic.o" "$inputs/crtend_android.o" "$(command -v debugfs)" "$prefix/bionic"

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
prefix=$cache/install
export PATH="$prefix/rust/bin:$PATH" RUSTC="$prefix/rust/bin/rustc"
export CARGO_HOME="$cache/cargo" CARGO_TARGET_DIR="$cache/target"
cargo build --locked --manifest-path runtime/managed-fixture/Cargo.toml
cargo build --locked --features nested-apk-stream --bin ddb-nested-apk-reader
export DDB_SIGNED_ASSET_READER="$CARGO_TARGET_DIR/debug/ddb-nested-apk-reader"
lib=$prefix/usr/lib/x86_64-linux-gnu
export LD_LIBRARY_PATH="$lib"
python3 -c 'import ctypes, sys; ctypes.CDLL(sys.argv[1])' "$lib/libLLVM.so.19.1" ||
    die "Cannot load pinned LLVM 19. Check the shared libraries reported above."

out=$cache/result-${stage##*.}
bash tools/integrated-boot/run-fixture.sh "$CARGO_TARGET_DIR/debug/ddb-managed-fixture" \
    "$prefix/android-15" "$prefix/android-35/android.jar" "$prefix/dex2jvm.jar" "$out" \
    "$prefix/usr/bin/qemu-aarch64" "$prefix/usr/aarch64-linux-gnu" "$lib/libLLVM.so.19.1" \
    "$prefix/rust/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" "$RUSTC" \
    "$prefix/bionic" --gles --interaction --audio || die "Signed fixture failed. Check the runner diagnostics above."
echo "Verified signed fixture: $out"
