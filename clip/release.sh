#!/usr/bin/env bash
# Builds, signs and publishes the version in Cargo.toml as a GitHub release.
# Needs gh and the release key.
set -euo pipefail
cd "$(dirname "$0")"
repo=northloop-systems/amongusclip key=$HOME/.config/amongusclip/release.pem
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[[ -f $key ]] || { echo "The release key $key is missing" >&2; exit 1; }
if gh release view "v$version" -R $repo > /dev/null 2>&1; then echo "v$version is already published" >&2; exit 1; fi
public=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | xxd -p -c 64)
grep -q "\"$public\"" src/update.rs || { echo "The program expects another release key" >&2; exit 1; }
cargo build --release --locked
out=$(mktemp -d); trap 'rm -rf -- "${out:?}"' EXIT
cp "${CARGO_TARGET_DIR:-target}/release/amongusclip" install.sh "$out/"
cd "$out"
printf '{"version":"%s","url":"https://github.com/%s/releases/download/v%s/amongusclip","sha256":"%s"}\n' \
    "$version" $repo "$version" "$(sha256sum amongusclip | cut -d' ' -f1)" > amongusclip.json
openssl pkeyutl -sign -rawin -inkey "$key" -in amongusclip.json | xxd -p -c 200 > amongusclip.json.sig
gh release create "v$version" -R $repo --title "AmongUsClip $version" --notes "Run install.sh to install it." \
    amongusclip install.sh amongusclip.json amongusclip.json.sig
