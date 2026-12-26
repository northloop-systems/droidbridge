# Authored non-null JNI callback proof

This runs original AArch64 Rust code through the same QEMU user-mode fixture
sandbox as the [ELF proof](../translation-probe/). The Linux fixture executable
loads two guest ELF libraries via glibc. The Rust driver supplies a non-null
environment and opaque class token. The Rust guest method follows the
[JNI ABI](https://docs.oracle.com/en/java/javase/21/docs/specs/jni/functions.html#getversion)
and calls the function pointer in `GetVersion` slot 4. The driver's separate
callback counter must be exactly one and the method result must be 42.
A wrong JNI version, a missing callback slot, and a null class token must
all be rejected with the expected callback counts.

Only this one prefix of the JNI interface is modeled. Both caller and callback
are translated guest code. This is not a cross-host callback trampoline, a real
Java VM, Bionic, Android execution or an APK/game launch. QEMU remains a
fixture tool, not a shipping Android backend dependency.

## Reproduce

Use the tools and private scratch setup in the [ELF proof instructions](../translation-probe/README.md).
Additionally, use Rust 1.85.1 with its exact official AArch64 Linux Android
target installed in the isolated toolchain; no Android SDK or NDK is needed.
The published `rust-std-1.85.1-aarch64-linux-android.tar.gz` package SHA-256
is `77b0ad41b154598f013ee44311a704b358e0bc72d4725edf17170647d838e850`
per [Rust's release manifest](https://static.rust-lang.org/dist/channel-rust-1.85.1.toml).
The script additionally pins the Rust compiler and guest core artifact bytes.

```sh
bash tools/jni-probe/run-qemu-jni-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc"
```

All inputs to the executable side of this test are authored fixture code or
the pinned emulator and guest libc/loader. Do not point it at game or personal
data. Failure to establish namespaces or satisfy resource limits fails the test.
