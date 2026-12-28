#!/usr/bin/env bash
# Builds, signs and publishes DroidBridge's runtime as a GitHub release, with the
# version in the main Cargo.toml. Launchers such as AmongUsClip download it.
# Needs the DDB_* variables of src/main.rs, gh, and the release key.
set -euo pipefail
cd "$(dirname "$0")"
repo=northloop-systems/droidbridge key=$HOME/.config/amongusclip/release.pem file=droidbridge-linux-x86_64.tar.zst
version=$(sed -n 's/^version = "\(.*\)"/\1/p' ../../Cargo.toml | head -n 1)
[[ -f $key ]] || { echo "The release key $key is missing" >&2; exit 1; }
if gh release view "v$version" -R $repo > /dev/null 2>&1; then echo "v$version is already published" >&2; exit 1; fi
# The tag must be the code that was built.
[[ -z $(git status --porcelain) ]] || { echo "Commit your changes first" >&2; exit 1; }
commit=$(git rev-parse HEAD)
git fetch -q origin
[[ -n $(git branch -r --contains "$commit") ]] || { echo "Push this commit first" >&2; exit 1; }
out=$(mktemp -d); trap 'rm -rf -- "${out:?}"' EXIT
cargo run --release --locked -- "$out/$file"
cd "$out"
# "interface" changes when launchers must start the runtime in a new way.
printf '{"version":"%s","interface":1,"url":"https://github.com/%s/releases/download/v%s/%s","sha256":"%s"}\n' \
    "$version" $repo "$version" $file "$(sha256sum $file | cut -d' ' -f1)" > droidbridge.json
openssl pkeyutl -sign -rawin -inkey "$key" -in droidbridge.json | xxd -p -c 200 > droidbridge.json.sig
gh release create "v$version" -R $repo --target "$commit" --title "DroidBridge $version" --notes "Runtime for launchers such as AmongUsClip." \
    $file droidbridge.json droidbridge.json.sig
