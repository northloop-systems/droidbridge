#!/usr/bin/env bash
# Builds, signs and publishes DroidBridge as a GitHub release, with the version in
# the main Cargo.toml. Programs that use DroidBridge download it from there.
# Needs the DDB_* variables of src/main.rs, gh, and DDB_RELEASE_KEY: the file with
# the ed25519 key whose public half those programs know.
set -euo pipefail
cd "$(dirname "$0")"
repo=northloop-systems/droidbridge key=${DDB_RELEASE_KEY:?set it to the release key file} file=droidbridge-linux-x86_64.tar.zst
version=$(sed -n 's/^version = "\(.*\)"/\1/p' ../../Cargo.toml | head -n 1)
[[ -f $key ]] || { echo "The release key $key is missing" >&2; exit 1; }
if gh release view "v$version" -R $repo > /dev/null 2>&1; then echo "v$version is already published" >&2; exit 1; fi
# The tag must be the code that was built.
[[ -z $(git status --porcelain) ]] || { echo "Commit your changes first" >&2; exit 1; }
commit=$(git rev-parse HEAD)
git fetch -q origin
[[ -n $(git branch -r --contains "$commit") ]] || { echo "Push this commit first" >&2; exit 1; }
# QEMU's and Java's licenses ask for their source code next to the programs. It
# only changes with them, so it has a release of its own.
sources=sources-$(cat sources.lock ../qemu/* | sha256sum | cut -c1-8)
out=$(mktemp -d); trap 'rm -rf -- "${out:?}"' EXIT
if ! gh release view "$sources" -R $repo > /dev/null 2>&1; then
    mkdir "$out/$sources"
    while read -r sum url; do
        [[ $sum != \#* ]] || continue
        curl -fL --proto =https -o "$out/$sources/${url##*/}" "$url"
        echo "$sum  $out/$sources/${url##*/}" | sha256sum -c --quiet
    done < sources.lock
    cp -r sources.lock ../qemu "$out/$sources/"
    tar -cf "$out/droidbridge-$sources.tar" -C "$out" "$sources"
    # Never the latest release: programs look there for DroidBridge itself.
    gh release create "$sources" -R $repo --target "$commit" --latest=false --title "Source code of QEMU and Java" \
        --notes "The source code of the GPL and LGPL programs in DroidBridge's releases. See THIRD_PARTY.md." "$out/droidbridge-$sources.tar"
fi
cargo run --release --locked -- "$out/$file"
cd "$out"
# "interface" changes when the options of bin/droidbridge change in a way that breaks callers.
printf '{"version":"%s","interface":2,"url":"https://github.com/%s/releases/download/v%s/%s","sha256":"%s"}\n' \
    "$version" $repo "$version" $file "$(sha256sum $file | cut -d' ' -f1)" > droidbridge.json
openssl pkeyutl -sign -rawin -inkey "$key" -in droidbridge.json | xxd -p -c 200 > droidbridge.json.sig
gh release create "v$version" -R $repo --target "$commit" --title "DroidBridge $version" --notes "Runs Android apps on Linux. See the readme for what works. THIRD_PARTY.md lists the other programs in it; the source code of QEMU and Java is in the release $sources." \
    $file droidbridge.json droidbridge.json.sig
