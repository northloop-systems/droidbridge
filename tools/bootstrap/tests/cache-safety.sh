#!/usr/bin/env bash
set -euo pipefail
umask 077
helper=$(cd "$(dirname "$0")/.." && pwd)/cache-safety.sh
lab=$(mktemp -d)
trap 'rm -rf -- "$lab"' EXIT
pass=0
run() (
    die() { echo "Bootstrap: $*" >&2; exit 1; }
    source "$helper"
    prepare_bootstrap_cache "$1"
    if [[ $# == 2 ]]; then private_cache_file_if_present "$(cache_download_path "$2")"; fi
)
refuse() {
    local path=$1 reason=$2
    shift 2
    if run "$path" "$@" >"$lab/log" 2>&1; then
        echo "unexpected acceptance: $path" >&2; exit 1
    fi
    grep -F "$reason" "$lab/log" >/dev/null
    pass=$((pass+1))
}
mkdir "$lab/outside"
printf 'unchanged\n' > "$lab/outside/victim"
for component in target target/bootstrap target/bootstrap/downloads target/bootstrap/install target/bootstrap/cargo target/bootstrap/target; do
    path="$lab/case-$pass"
    mkdir -p -- "$path/$(dirname "$component")"
    ln -s "$lab/outside" "$path/$component"
    refuse "$path" 'Unsafe cache directory'
    [[ $(cat "$lab/outside/victim") == unchanged ]]
done
for linked in lock downloads/.hidden downloads/file; do
    path="$lab/case-$pass"
    mkdir -p "$path/target/bootstrap/downloads"
    ln -s "$lab/outside/victim" "$path/target/bootstrap/$linked"
    if [[ $linked == lock ]]; then refuse "$path" 'Unsafe cache file'; else
        refuse "$path" 'Unsafe cache file' "https://example.invalid/${linked##*/}?format=TEXT"
    fi
    [[ $(cat "$lab/outside/victim") == unchanged ]]
done
path="$lab/case-$pass"
mkdir -p "$path/target/bootstrap/downloads"
mkfifo "$path/target/bootstrap/lock"
refuse "$path" 'Unsafe cache file'
path="$lab/case-$pass"
mkdir -p "$path/target/bootstrap/downloads"
ln -s "$lab/nonexistent" "$path/target/bootstrap/downloads/dangling"
refuse "$path" 'Unsafe cache file' https://example.invalid/dangling
path="$lab/case-$pass"
mkdir -p "$path/target/bootstrap/downloads"
chmod 0777 "$path/target/bootstrap/downloads"
refuse "$path" 'group or other writable'
path="$lab/case-$pass"
mkdir -p "$path/target"
chmod 0775 "$path/target"
refuse "$path" 'group or other writable'
path="$lab/case-$pass"
mkdir -p "$path/target/bootstrap/downloads"
printf 'preserve
' > "$path/target/bootstrap/downloads/file"
chmod 0666 "$path/target/bootstrap/downloads/file"
refuse "$path" 'group or other writable' https://example.invalid/file
[[ $(cat "$path/target/bootstrap/downloads/file") == preserve ]]
path="$lab/valid"
mkdir "$path"
run "$path"
printf 'existing lock content\n' > "$path/target/bootstrap/lock"
run "$path"
[[ $(cat "$path/target/bootstrap/lock") == 'existing lock content' ]]
printf 'existing download content\n' > "$path/target/bootstrap/downloads/file"
run "$path" "https://example.invalid/file?format=TEXT"
[[ $(cat "$path/target/bootstrap/downloads/file") == 'existing download content' ]]
(
    exec 8>>"$path/target/bootstrap/lock"
    flock -n 8
    refuse "$path" 'Another bootstrap is running'
)
echo "Bootstrap cache safety: $pass refusal cases, existing regular lock/download preserved, lock contention refused."
