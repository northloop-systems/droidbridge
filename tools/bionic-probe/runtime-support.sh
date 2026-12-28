# Shared Android library fixture only. This script does not download or install an APEX.
verify_bionic_fixture() {
    local root="$1"
    check_sha256 "$root/bin/linker64" dc36b5feed26752e8f0758cff8d6dcdd63b1434c03d6692b58ba5c09399b1d16
    check_sha256 "$root/lib64/bionic/libc.so" 9f1f93bbd186af5c40a93f6ca4425bfdce82b7f3b9c730e59bb5c7fa598593cf
    check_sha256 "$root/lib64/bionic/libdl.so" 7e215e0e68372d779492438d1a8e0e53e63154812d506af830e6c3dbcaeb0607
    # Older cached fixtures only contain libc and libdl.
    if [[ -f "$root/lib64/bionic/libm.so" ]]; then
        check_sha256 "$root/lib64/bionic/libm.so" 74ec94e6aecf17ab8d56d2da151dd0756e21e8f53e567815cbf43c5266224c5b
    fi
    check_sha256 "$root/crtbegin_dynamic.o" ee648dc6df589fcd340ca31bface017523496b7dd06bc374f9326d495bb5e328
    check_sha256 "$root/crtend_android.o" 2f89520a87eda055c7f2d5c0596c7709f2db21dfd31f12ab4fd1aecb4d1cb77f
}

link_bionic_fixture() {
    local root="$1" out="$2"
    shift 2
    unshare -Urn -- "$lld" -flavor gnu -m aarch64linux -pie --no-undefined --hash-style=gnu -z noexecstack \
        --dynamic-linker /system/bin/linker64 -e _start --defsym=main=ddb_fixture_main \
        --undefined=ddb_fixture_main -rpath '$ORIGIN' -o "$out" "$root/crtbegin_dynamic.o" "$@" \
        "$root/lib64/bionic/libc.so" "$root/lib64/bionic/libdl.so" "$root/crtend_android.o"
}

sandboxed_bionic() {
    local fixture="$1" executable="$2" root="$3"
    local -a math_mount=()
    local -a apk_mount=()
    local library_path=/apex/com.android.runtime/lib64/bionic
    if [[ $executable == bionic_jni_harness && -f "$fixture/.ddb-dynamic-search" ]]; then
        library_path+=:/fixture
    fi
    if [[ -f "$root/lib64/bionic/libm.so" ]]; then
        math_mount=(--ro-bind "$root/lib64/bionic/libm.so" /apex/com.android.runtime/lib64/bionic/libm.so)
    fi
    if [[ -f "$fixture/base.apk" && ! -L "$fixture/base.apk" ]]; then
        apk_mount=(--ro-bind "$fixture/base.apk" /base.apk)
    fi
    case "$executable" in bionic_jni_harness|bionic_services_harness) ;; *) return 1 ;; esac
    # Android Scudo reserves 8.25 GiB of virtual address space at startup. Unity's
    # dynamic heap needs more than 256 MiB of data, so keep a separate 768 MiB data
    # limit, CPU/wall bounds, and no core or network access.
    # A full signed package loads whole scenes. Unity commits its heap in 16 MiB
    # blocks and crashes when one is refused, so packages get larger bounds.
    local data=805306368 cpu=35 wall=50s space=17179869184
    if (( ${#apk_mount[@]} )); then data=2147483648 cpu=240 wall=240s; fi
    # A live session shares only its command and input pipes, and ends when the
    # viewer closes them. DDB_HOME keeps the app's data between sessions.
    local -a live_mount=() home_mount=(--size 16777216 --tmpfs /tmp)
    if (( ${#apk_mount[@]} )) && [[ -n ${DDB_LIVE:-} ]]; then
        data=4294967296 cpu=unlimited wall=0 space=68719476736
        live_mount=(--ro-bind "$DDB_LIVE" /ddb-live)
        if [[ -n ${DDB_HOME:-} ]]; then home_mount=(--bind "$DDB_HOME" /tmp); fi
    fi
    unshare -Urn -- timeout --kill-after=2s "$wall" \
        prlimit --as="$space" --data="$data" --cpu="$cpu" --nofile=128 --core=0 -- \
        bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
        --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
        --setenv ANDROID_ROOT /system --setenv ANDROID_DATA /data \
        --setenv LD_LIBRARY_PATH "$library_path" \
        --ro-bind "$qemu" /qemu-aarch64 \
        --ro-bind "$root/bin/linker64" /apex/com.android.runtime/bin/linker64 \
        --ro-bind "$root/lib64/bionic/libc.so" /apex/com.android.runtime/lib64/bionic/libc.so \
        --ro-bind "$root/lib64/bionic/libdl.so" /apex/com.android.runtime/lib64/bionic/libdl.so \
        "${math_mount[@]}" \
        --symlink /apex/com.android.runtime/bin/linker64 /system/bin/linker64 \
        --ro-bind "$fixture" /fixture "${apk_mount[@]}" "${live_mount[@]}" --dir /data --proc /proc --dev /dev \
        "${home_mount[@]}" --chdir /fixture \
        /qemu-aarch64 -L / -s 1048576 "/fixture/$executable"
}
