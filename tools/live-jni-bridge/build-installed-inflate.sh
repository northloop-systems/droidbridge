#!/usr/bin/env bash
set -euo pipefail
umask 077
[[ $# == 5 ]] || { echo 'Usage: build-installed-inflate.sh RUSTC LLD BIONIC_ROOT ZLIB_RS_SOURCE NEW_OUT_DIR' >&2; exit 1; }
rustc=$(realpath "$1")
lld=$(realpath "$2")
bionic=$(realpath "$3")
source=$(realpath "$4")
out=$(realpath -m "$5")
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
# Exact dependency checksums from the Cargo.lock package and vendored inventory.
python3 -I - "$source" <<'PY'
from pathlib import Path
import hashlib,json,sys
root=Path(sys.argv[1])
metadata=root/".cargo-checksum.json"
data=json.loads(metadata.read_text())
assert data["package"]=="7e4ed0bf7436019eef56a2c8f4a7a7b420b63852ef94040b93a82877682feb14"
assert hashlib.sha256(metadata.read_bytes()).hexdigest()=="c79cc1b46aebc8e76686193923c0d603b42f3000a7ead17ba03f316e5f82088e"
for name,digest in data["files"].items():
    path=root/name
    assert path.is_file() and not path.is_symlink()
    assert hashlib.sha256(path.read_bytes()).hexdigest()==digest, name
PY
bash "$here/build-installed-ndk.sh" "$rustc" "$lld" "$bionic" "$out"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
args=(--edition=2021 --target=aarch64-linux-android -C panic=abort -C relocation-model=pic -C opt-level=2)
# No default allocation feature: only our capped C allocator is supplied.
unshare -Urn -- "$rustc" "${args[@]}" --crate-type rlib --crate-name zlib_rs --cfg 'feature="__internal-api"' \
    -A unused_mut -A dead_code -D warnings "$source/src/lib.rs" -o "$scratch/libzlib_rs.rlib"
unshare -Urn -- "$rustc" "${args[@]}" --crate-type staticlib --crate-name ddb_inflate -D warnings \
    --extern "zlib_rs=$scratch/libzlib_rs.rlib" "$repo/compat/zlib-inflate/lib.rs" -o "$scratch/zlib.a"
unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
    --version-script="$repo/compat/zlib-inflate/exports.map" --soname libz.so -o "$out/libz.so" \
    --whole-archive "$scratch/zlib.a" --no-whole-archive "$bionic/lib64/bionic/libc.so"
readelf -h "$out/libz.so" | grep -E 'Machine:.*AArch64' >/dev/null
(cd "$out"; sha256sum -- libandroid.so liblog.so libz.so > ndk-inflate-v1.sha256)
chmod 400 "$out/"{libz.so,ndk-inflate-v1.sha256}
