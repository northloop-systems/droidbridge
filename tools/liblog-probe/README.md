# Narrow Android native logging compatibility proof

This implements five [Android NDK logging symbols](https://developer.android.com/ndk/reference/group/logging)
as a small, reusable Rust discard sink in `compat/liblog`. The proof makes an
AArch64 ELF `liblog.so`, links an authored caller with a real `DT_NEEDED` entry
and runs the pair offline under the pinned QEMU fixture sandbox. The shared
object has no library dependencies.

| Symbol(s) | Supported behavior |
| --- | --- |
| `__android_log_write`, `__android_log_buf_write` | Main buffer only (`0`), priorities VERBOSE through FATAL (`2…7`), a nullable tag and non-null message pointer. Return `1` for accepted-and-discarded; `-EPERM` otherwise. Writes default to VERBOSE unless overridden. |
| `__android_log_is_loggable` | VERBOSE through FATAL; use the process minimum if set, otherwise the caller's fallback. Invalid priorities and invalid effective fallbacks return false. SILENT suppresses all writes. Tags are ignored. |
| `__android_log_set_minimum_priority`, `__android_log_get_minimum_priority` | Process-wide atomic setting. Accept VERBOSE through SILENT or DEFAULT (`1`, which clears the override); setter returns previous value. An invalid setter input returns current value without changing it. |

A successful call **does not produce a log record**. Neither tag nor message
bytes are read, copied, interpreted, retained, or forwarded. There is no logd,
property lookup, per-tag filtering, callback or abort handler; variadic
`__android_log_print`/`__android_log_vprint` and other unimplemented symbols are
absent, not fake successes. Handling for malformed values is local policy,
not a claim about what arbitrary Android versions do.

The caller uses authored fixed strings (including format operators), null
and opaque unreadable pointer values. This tests the native signatures and
subset above using the Android Rust target but a **Linux/glibc fixture loader**.
It is not evidence for Android/Bionic linkage, proprietary APK/game launch,
hardware graphics or wider Android compatibility.

## Reproduce

```sh
cargo test --offline --locked --manifest-path compat/liblog/Cargo.toml
```

Use the isolated inputs from the [ELF](../translation-probe/README.md) and
[JNI](../jni-probe/README.md) proofs for the AArch64 replay:

```sh
bash tools/liblog-probe/run-qemu-liblog-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc"
```

The script requires an exact exported symbol set, three fixed output markers
without guest text or diagnostics, and loader failure with `liblog.so` absent.
Do not point this proof at app/game code. Input pin and sandbox failures fail
the proof rather than weakening the environment.
