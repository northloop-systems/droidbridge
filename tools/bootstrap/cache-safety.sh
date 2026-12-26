# Sourced by the bootstrap and its isolated cache safety tests.
# Existing directories must be owned real directories and not writable by
# another user. Never change permissions or repair an existing path.
private_cache_directory() {
    local path=$1 mode
    if [[ ! -e $path && ! -L $path ]]; then mkdir -- "$path" || die "Cannot create cache directory: $path"; fi
    [[ ! -L $path && -d $path && -O $path ]] || die "Unsafe cache directory (expected owned real directory): $path"
    mode=$(stat -c '%a' -- "$path") || die "Cannot inspect cache directory: $path"
    (( (8#$mode & 022) == 0 )) || die "Unsafe cache directory (group or other writable): $path"
}

private_cache_file_if_present() {
    local path=$1 mode
    if [[ ! -e $path && ! -L $path ]]; then return 0; fi
    [[ ! -L $path && -f $path && -O $path ]] || die "Unsafe cache file (expected owned regular file): $path"
    mode=$(stat -c '%a' -- "$path") || die "Cannot inspect cache file: $path"
    (( (8#$mode & 022) == 0 )) || die "Unsafe cache file (group or other writable): $path"
}

prepare_bootstrap_cache() {
    local root=$1
    cache=$root/target/bootstrap
    private_cache_directory "$root/target"
    private_cache_directory "$cache"
    private_cache_directory "$cache/downloads"
    # Reject malicious optional paths before any fetch or installation action.
    local path
    for path in "$cache/install" "$cache/cargo" "$cache/target"; do
        if [[ -e $path || -L $path ]]; then private_cache_directory "$path"; fi
    done
    private_cache_file_if_present "$cache/lock"
    # Append opens without truncation. Cache directories disallow writes by
    # other users; same-UID concurrent malicious modification is out of scope.
    exec 9>>"$cache/lock" || die "Cannot open cache lock: $cache/lock"
    private_cache_file_if_present "$cache/lock"
    [[ "$cache/lock" -ef /proc/self/fd/9 ]] || die "Cache lock changed while opening: $cache/lock"
    flock -n 9 || die "Another bootstrap is running"
}

cache_download_path() {
    local name=${1##*/}
    name=${name%%\?*}
    [[ -n $name && $name != . && $name != .. ]] || die "Invalid locked download filename"
    printf '%s\n' "$cache/downloads/$name"
}
