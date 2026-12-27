# Explicit guest inflate-only ABI

This lane provides actual Bionic ARM64 shared-library decompression, not a
system libz substitution or a full zlib implementation. It builds the
already-pinned zlib-rs 0.6.10 dependency without its default allocator or
standard library, using the supplied verified offline vendor directory.

```sh
bash tools/live-jni-bridge/build-installed-inflate.sh RUSTC LLD BIONIC_ROOT ZLIB_RS_SOURCE NEW_NDK_DIR
```

The loader's separate `--ndk-inflate-v1 NEW_NDK_DIR NATIVE_BYTE_BUDGET` profile
adds exactly `libz.so` to the usual scalar services. Existing registry
profiles and package-provided reserved runtime names remain unchanged.

Exports are limited to `zlibVersion`, `inflateInit_`, `inflateInit2_`,
`inflate`, `inflateReset`, and `inflateEnd`. It admits zlib-wrapped and
raw DEFLATE windows 8–15, and the upstream InflateFlush variants. Custom
allocators, gzip, dictionary provisioning, deflate/compression, copying
native state, and other exports are not implemented.

The API follows the C ABI pointer/buffer validity contract for native guest
code, including specifically initialized input and allocator fields before
initialization; other fields need not be initialized. Callers must not invoke
private allocator function pointers directly or modify the private state.
This is not additional isolation from arbitrary native guest code. Calls serialize against an exact stream-address/state registry;
copied or retired records are refused. Limits: 16 streams, at most 256 KiB
per internal allocation, 16 MiB per input/output chunk. Upstream streaming
return codes, pointer progress, byte totals and checksum validation remain
intact. The existing sandbox bounds whole-process memory, I/O and wall time.

Test the authored, independently signed fixture through the same installed
APK launcher:

```sh
bash tools/managed-boot/tests/external-inflate/run.sh \
    SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR READER RENDERER \
    QEMU CROSS LIBLLVM LLD RUSTC BIONIC ZLIB_RS_SOURCE
```

It compares independent zlib/raw compression vectors to actual ARM64 output,
exercises short streaming buffers, reset, malformed input, version/size
refusal, copied-state refusal and stream-cap recovery. The signed module
must have its actual libz dependency admitted by the explicit profile.
No commercial APKs or vendor binaries are included.
