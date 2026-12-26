# Authored software native-window surface

The [native window ABI](https://developer.android.com/ndk/reference/group/a-native-window)
allows a CPU caller to lock a surface, write pixels, and post it. This narrow
Rust shim implements the eight simple window operations needed for that path
(acquire, release, width, height, format, set geometry, lock and post).
It is one synthetic in-process surface, not a real display or GPU. A
DroidBridge-internal factory creates the surface and owns its initial ref;
two internal readback helpers observe the last accepted post and sequence.

Only RGBA_8888 (format 1) is supported; dimension bounds are 1–128 pixels per
axis. Zero dimensions in setBuffersGeometry reset to the base size (both
must be zero together), and format 0 resets to RGBA_8888. The stride is in
pixels and is aligned to four pixels. Each lock clears staging, requires the
full area to be redrawn, returns a complete C-layout buffer, and can fill
the optional dirty rect with the actual full bounds. Duplicate lock, resize
while locked and post without lock reject. Posting publishes tight RGBA
bytes, excluding row padding, to a distinct backing store. A subsequent
lock does not affect the previous published bytes. The refcount and token
generation enforce handle lifetime; releasing the last ref while locked is
a no-op until an explicit release after posting. Unsupported/null/invalid
values return errors or no-op for void APIs.

Opaque window pointers are tokens, not dereferenced. C output and staging
pointers obey native ABI lifetimes: output must be valid, aligned,
exclusive, and non-overlapping, and the producer must finish all access
to a locked buffer before post. This is not a process isolation/safe
arbitrary-pointer mechanism. There is no surface-from-Java, dynamic
window queue, GPU, EGL/GLES, Vulkan or native Android/Bionic loading.
The libandroid.so built here is an isolated proof artifact, not a combined
runtime library.

## Actual pixel proof

Host tests exercise lifecycle and exact buffer layout, bounds, row padding
poison, exact visible pixels, previous-frame isolation, dimension resets,
reference ownership, allocation/reallocation and maximum-size readbacks.
An independent authored AArch64 guest links to the generated libandroid.so,
locks a padded 5×3 window and draws 15 distinct RGBA pixels. The Linux
harness emits the **actual posted 60-byte buffer** (not a guest-reported
hash). The host computes expected pixels independently and compares every
byte plus prints their SHA-256. Wrong-library and unsupported-state cases
reject. The fixture uses the pinned Linux/glibc QEMU test loader only.

```sh
cargo test --offline --locked --manifest-path compat/native-window/Cargo.toml
bash tools/native-window-probe/run-qemu-native-window-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc"
```

See [ELF](../translation-probe/README.md) and [JNI](../jni-probe/README.md)
for pinned toolchain setup. No desktop windows, proprietary binaries,
network, host GPU, game, or APK execution are part of this proof.
