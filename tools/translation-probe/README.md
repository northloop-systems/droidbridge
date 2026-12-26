# Synthetic AArch64 CPU and ELF proof

This is a Linux user-space test, **not an Android app runner**. It builds two
authored AArch64 shared libraries and a separate AArch64 Linux executable. The
program loads the first library with guest glibc `dlopen`, resolving its
`DT_NEEDED` second library, and finds a C function with a JNI name and ABI using
guest `dlsym`. It passes null for the two JNI pointers: there is no VM, Java
object or live JNI environment. It expects `nativeProbe(17)` to return 42. The
negative run removes the companion library and requires a loader error.

The cloud proof ran on Linux x86_64, with no window or GPU, and all three
positive runs returned 42. The missing library test exited 3 as expected.
This does not establish Bionic compatibility, ART, Android services, graphics,
or any ability to launch an APK. The runtime DDB builds will supply Android
behavior independently. QEMU is a fixture reference, not a required runtime
dependency for DDB.

## Reproduce

Use the exact published Debian Trixie packages below; run no maintainer scripts
and make no system package changes. Unpack to an owned scratch directory.

| Package | Version | Package SHA-256 |
|---|---|---|
| [qemu-user:amd64](https://packages.debian.org/trixie/amd64/qemu-user/download) | `1:10.0.13+ds-0+deb13u1` | `ca6ede739327a20ae5a3498230c8a3a9a072c586e131bc6bcc1201eb1725e336` |
| [libc6-arm64-cross](https://packages.debian.org/trixie/all/libc6-arm64-cross/download) | `2.41-11cross1` | `82cd3a0c6754d36cb5a7acbd9fa64c38080a681608c41165736dc88438acfc71` |

Retain the QEMU and GNU libc license notices furnished in the packages. No
third-party artifacts are copied into this repository. Use LLVM 19's shared
library and an LLVM LLD that supports AArch64; the cloud run used
`libLLVM.so.19.1` and LLD from Rust 1.85.1. The build also requires Python 3,
`readelf`, coreutils, util-linux, and bubblewrap with user namespaces.

```sh
bash tools/translation-probe/run-qemu-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
```

The script requires the exact LLVM and LLD file hashes from the verified cloud toolchain,
and checks the emulator, guest loader and libc hashes. Use only toolchains you trust. Network is denied
by an outer namespace; bubblewrap allows read-only access only to the two guest
system files and the authored fixture directory, plus minimal device/proc
mounts and a small scratch tmpfs. Each run has a 768 MiB virtual-memory cap,
10 seconds CPU and 15 seconds wall time. If either namespace is unavailable,
the proof fails. Do not relax it or pass game files.
