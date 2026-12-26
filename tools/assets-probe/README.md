# Authored in-memory Android asset contract

DDB's `compat/assets` crate looks up only a caller-supplied catalog of memory
slices. Each opened asset gets an independent cursor. Its read/EOF, lengths
and seek-within-asset behavior follows the public
[Android NDK asset API](https://developer.android.com/ndk/reference/group/asset)
and [AOSP's seek rules](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/libs/androidfw/Asset.cpp).
The access mode is a hint; the data is already resident in memory regardless of
the hint. No loader, filesystem, network, package parser, or Java dependency is
linked into the crate.

The fixture uses only a four-byte authored in-memory payload. It makes real
AArch64 C ABI calls to fixture-only `AAsset_read`, `AAsset_seek64`,
`AAsset_getLength64` and `AAsset_getRemainingLength64` wrappers. It checks
partial reads, EOF, a relative seek, a second cursor, and that an unsuccessful
seek preserves the original position. It doesn't ship a `libandroid.so`,
convert a Java AssetManager, extract assets, or run an Android app.
QEMU is only a Linux ELF fixture tool.

## Run offline

Use the pinned QEMU/guest libc, LLVM, LLD, Rust and ARM64 Rust target
from the [ELF](../translation-probe/README.md) and
[JNI fixture setup](../jni-probe/README.md). There are no new third-party binaries.

```sh
cargo test --locked --offline --manifest-path compat/assets/Cargo.toml

bash tools/assets-probe/run-qemu-assets-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc"
```

The guest uses the same isolated fixture runner with no network, shared user
files, display, or GPU. Never pass a proprietary asset to it; the input is
entirely fixed in the source.
