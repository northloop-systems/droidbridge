# Android's own C library

`prepare.sh` takes the linker, `libc`, `libdl` and `libm` of Android 14 for ARM64 out of
Google's official package. DroidBridge runs apps with them. They are not in this
repository. `support.sh` has what the build scripts share, such as their checksums.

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
  They do not provide the runtime libraries: programs are linked with the
  real `libc.so` and `libdl.so`.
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
bash tools/bionic/prepare.sh \
  "$scratch/runtime-arm64.apex" "$scratch/crtbegin_dynamic.o" \
  "$scratch/crtend_android.o" "$trusted_debugfs" "$scratch/new-bionic-root"
```

`tools/bootstrap/run.sh` does all of this. It only reads the package, without mounting it
and without a network. There is no Android service here to write
`/linkerconfig/ld.config.txt`, so the linker warns about that.

QEMU needs a limit of more than 8.25 GiB of addresses, as Android's allocator reserves
that much.
