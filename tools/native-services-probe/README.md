# Integrated native-service frame gate

This proof connects an authored raster frame to the ARM64 guest's actual
native-window CPU surface. It takes exactly 3072 bytes (32×24 tightly packed
RGBA_8888) on stdin, and on success writes only the actual posted 3072-byte
frame to stdout. The host compares every input and output byte across three
isolated executions; hash/check diagnostics go to stderr.

The authored guest shared library has actual ELF dependencies on the narrow
liblog and combined libandroid built from the independent AConfiguration
and ANativeWindow contracts. It validates configuration qualifiers, logs
through the deliberate **discard-only** sink, creates a software window,
locks its real backing memory, writes each guest pixel, posts it and
reads back that published frame. A separate Linux/glibc AArch64 harness
receives exactly one input via a bounded read and sends the guest output
back. Missing either native-service library must fail loading.

Use only authored synthetic frames, never APK, game, camera or personal
data. There is no UI window or GPU; the test does not boot Android, Bionic,
ART, EGL/GLES or an APK. The frame production itself is external to the
guest; this proves the native service delivery stage, not scene rendering
performance or gameplay.

## Replay

With the already pinned ELF/JNI proof tools:

```sh
bash tools/native-services-probe/run-qemu-native-services-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc" < authored.rgba > posted.rgba
cmp authored.rgba posted.rgba
```

The optional sixth argument `--self-test` generates a known 32×24
background/rectangle frame rather than reading stdin. Wrong-length frames
are rejected without guest execution; both missing-library controls must
also pass. The same input/output byte contract can be driven by the
integrated managed Activity → Rust raster fixture.
