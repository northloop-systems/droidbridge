# Official Bionic fixture inputs

The integrated authored-APK test can opt into real Android 14 ARM64 Bionic in
both native stages. This is a private offline test sysroot, not an installed
Android system. The runtime files are not vendored or redistributed by DDB.

## Provenance

- Google's [Android 14 Runtime APEX prebuilt commit](https://android.googlesource.com/platform/prebuilts/runtime/+/98857cec0a64b4524a3d1acfa9848dd7a8f3487b)
  documents the build for ARM64. The [exact 13,881,344-byte APEX](https://android.googlesource.com/platform/prebuilts/runtime/+/98857cec0a64b4524a3d1acfa9848dd7a8f3487b/mainline/runtime/apex/com.android.runtime-arm64.apex)
  has Git blob `26a7749e9b232184112897144c97128073776f2a` and SHA-256
  `83bf0dce249728dae48149b80d28b48115c54adad95a352120d58a6ac669d1fc`.
  The [APEX package metadata](https://android.googlesource.com/platform/prebuilts/runtime/+/98857cec0a64b4524a3d1acfa9848dd7a8f3487b/mainline/runtime/apex/Android.bp)
  identifies Apache-2.0. The preparer keeps the original bundled notice, which
  lists licensing for the included files, including Bionic's BSD components.
- Google's [NDK r26 arm64 API 34 sysroot](https://android.googlesource.com/toolchain/prebuilts/ndk/r26/+/813a4b2cfc8aaae08d5a0e10df098a7d690dbae1/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/34)
  provides only the two startup objects: `crtbegin_dynamic.o` (3,792 bytes,
  blob `0da2c3ebf51da5c24f1a3987509f28efb33b7c1c`) and `crtend_android.o`
  (1,248 bytes, blob `4cce7f0e6da407a836858c528aa1818458bf07d0`).
  They do not provide the runtime libraries. The fixture links and binds
  the real APEX `libc.so` and `libdl.so`, not NDK stubs.
- To download from a Gitiles file page, use its **file** link and base64-decode
  the official response. Verify the exact byte counts and published Git blobs
  (`git hash-object --no-filters FILE`) before extraction. The helper also
  checks all three SHA-256 pins and the exact extracted ELF hashes.
- Use a trusted e2fsprogs `debugfs`. The cloud author used Debian 13 amd64
  `e2fsprogs`, `libext2fs2t64` and `libss2` version
  `1.47.2-3+b12` from the official Debian archive, checked against their
  [e2fsprogs](https://packages.debian.org/trixie/amd64/e2fsprogs/download),
  [libext2fs](https://packages.debian.org/trixie/amd64/libext2fs2t64/download)
  and [libss](https://packages.debian.org/trixie/amd64/libss2/download)
  SHA-256 metadata. No host package install is required: extract the verified
  packages into scratch using `dpkg-deb -x`, and point `LD_LIBRARY_PATH` at
  those trusted private library bytes for the **preparation step only**.

```sh
bash tools/bionic-probe/prepare-fixture-root.sh \
  "$scratch/runtime-arm64.apex" "$scratch/crtbegin_dynamic.o" \
  "$scratch/crtend_android.o" "$trusted_debugfs" "$scratch/new-bionic-root"
```

Pass the resulting directory as the optional eleventh argument of
[`tools/integrated-boot/run-fixture.sh`](../integrated-boot/README.md).
Omitting it intentionally selects the independent older glibc comparison.
Supplying it requires all Bionic files to match; there is no fallback.

The preparer uses read-only userspace extraction of three exact files and the
notice, with no loop device, privileged mount, host install or network.
QEMU runs the authored PIE through `/system/bin/linker64` in an independently
network- and mount-isolated process; only the selected loader/libc/libdl and
authored guest directory are bound. With no full Android service to generate
`/linkerconfig/ld.config.txt`, Bionic emits its normal warning. The native
service gate permits exactly this warning and rejects other stderr.

The older 768 MiB **virtual** cap disallows Scudo's 8.25 GiB virtual
reservation. Bionic mode uses a finite 10 GiB virtual ceiling, a separate
256 MiB data cap, a 10 s CPU / 15 s wall limit and no core dumps. A standalone
real fixture run used 8,064 KiB maximum child RSS; this is not a general Android
app memory benchmark. No ART, EGL/GLES, network, hardware accelerator or user
game runs here.
