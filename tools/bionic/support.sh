# What the build scripts share: the pinned tools and Android's own libraries.
check_sha256() {
    local actual
    actual=$(sha256sum -- "$1")
    if [[ ${actual%% *} != "$2" ]]; then
        printf 'Unexpected SHA-256 for %s\n' "$1" >&2
        exit 1
    fi
}
# The build has no network.
offline() { unshare -Urn -- "$@"; }

# Sets rustc and lld, and checks them.
use_rust() {
    rustc=$(realpath -- "$1") lld=$(realpath -- "$2")
    check_sha256 "$rustc" f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed
    check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
    check_sha256 "$(offline "$rustc" --print target-libdir --target aarch64-linux-android)/libcore-6f8b00eca5564f3a.rlib" \
        a1ede75c46a413b0aab47407ba31c9d130370009f65cd3733737ad43bcfd6955
}
# Sets bionic to the folder that prepare.sh made, and checks it.
use_bionic() {
    bionic=$(realpath -- "$1")
    check_sha256 "$bionic/bin/linker64" dc36b5feed26752e8f0758cff8d6dcdd63b1434c03d6692b58ba5c09399b1d16
    check_sha256 "$bionic/lib64/bionic/libc.so" 9f1f93bbd186af5c40a93f6ca4425bfdce82b7f3b9c730e59bb5c7fa598593cf
    check_sha256 "$bionic/lib64/bionic/libdl.so" 7e215e0e68372d779492438d1a8e0e53e63154812d506af830e6c3dbcaeb0607
    check_sha256 "$bionic/lib64/bionic/libm.so" 74ec94e6aecf17ab8d56d2da151dd0756e21e8f53e567815cbf43c5266224c5b
    check_sha256 "$bionic/crtbegin_dynamic.o" ee648dc6df589fcd340ca31bface017523496b7dd06bc374f9326d495bb5e328
    check_sha256 "$bionic/crtend_android.o" 2f89520a87eda055c7f2d5c0596c7709f2db21dfd31f12ab4fd1aecb4d1cb77f
}

# Links a program for Android that starts at ddb_fixture_main.
link_program() {
    local out=$1
    shift
    offline "$lld" -flavor gnu -m aarch64linux -pie --no-undefined --hash-style=gnu -z noexecstack \
        --dynamic-linker /system/bin/linker64 -e _start --defsym=main=ddb_fixture_main \
        --undefined=ddb_fixture_main -rpath '$ORIGIN' -o "$out" "$bionic/crtbegin_dynamic.o" "$@" \
        "$bionic/lib64/bionic/libc.so" "$bionic/lib64/bionic/libdl.so" "$bionic/crtend_android.o"
}
# Links a library for Android: its file, then what goes in.
link_library() {
    local out=$1
    shift
    offline "$lld" -flavor gnu -m aarch64linux -shared --no-undefined -z noexecstack \
        --soname "${out##*/}" -o "$out" "$@" "$bionic/lib64/bionic/libc.so"
}
# Runs a program for Android from a folder, in a sandbox: QEMU, folder, program.
run_program() {
    # Android's allocator reserves 8.25 GiB of addresses at the start.
    offline timeout --kill-after=2s 50s \
        prlimit --as=17179869184 --data=805306368 --cpu=35 --nofile=128 --core=0 -- \
        bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
        --die-with-parent --clearenv --setenv LD_LIBRARY_PATH /apex/com.android.runtime/lib64/bionic \
        --setenv ANDROID_ROOT /system --setenv ANDROID_DATA /data \
        --ro-bind "$1" /qemu-aarch64 \
        --ro-bind "$bionic/bin/linker64" /apex/com.android.runtime/bin/linker64 \
        --ro-bind "$bionic/lib64/bionic" /apex/com.android.runtime/lib64/bionic \
        --symlink /apex/com.android.runtime/bin/linker64 /system/bin/linker64 \
        --ro-bind "$2" /fixture --dir /data --proc /proc --dev /dev --tmpfs /tmp --chdir /fixture \
        /qemu-aarch64 -L / -s 1048576 -cpu cortex-a76 "/fixture/$3"
}
