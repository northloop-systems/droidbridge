# Common support for the two generated guest fixtures, not a package launcher.
check_sha256() {
    local actual
    actual=$(sha256sum -- "$1")
    if [[ ${actual%% *} != "$2" ]]; then
        printf 'Unexpected SHA-256 for %s\n' "$1" >&2
        exit 1
    fi
}

verify_qemu_probe_inputs() {
    # Pin compilers and guest/emulator binaries to the verified proof environment.
    check_sha256 "$llvm" 3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a
    check_sha256 "$lld" 9d9f97540c7be749f7da3871135645d3bae254c60d49828c281ed43ccb229636
    check_sha256 "$qemu" 73cc2584f119f9e74c85c0a8549dbb6fd104ae3897a06a7500797f9e5b4d0943
    check_sha256 "$cross/lib/libc.so.6" ce67859ef338d8558a7fd7cff9a1effe5677ff9f7eea90641a2c051c51fab7ac
    check_sha256 "$cross/lib/ld-linux-aarch64.so.1" 393ca646b316f6cb31dc82dc72becff344bf6491458f98c07036fea73f1db55e
}

sandboxed_qemu() {
    case "$2" in linux_guest_probe|linux_jni_harness) ;; *) return 1 ;; esac
    # unshare first supplies an empty network namespace, independently of
    # bubblewrap's mount isolation. No host HOME, display, GPU or socket is bound.
    unshare -Urn -- timeout --kill-after=2s 15s prlimit --as=805306368 --cpu=10 --nofile=128 -- \
        bwrap --unshare-user --unshare-pid --unshare-ipc --unshare-uts --new-session \
        --die-with-parent --clearenv --setenv HOME /tmp --setenv LANG C \
        --ro-bind "$qemu" /qemu-aarch64 \
        --ro-bind "$cross/lib/libc.so.6" /sysroot/lib/libc.so.6 \
        --ro-bind "$cross/lib/ld-linux-aarch64.so.1" /sysroot/lib/ld-linux-aarch64.so.1 \
        --ro-bind "$1" /fixture --proc /proc --dev /dev --size 16777216 --tmpfs /tmp \
        --chdir /fixture /qemu-aarch64 -L /sysroot -s 1048576 "/fixture/$2"
}
