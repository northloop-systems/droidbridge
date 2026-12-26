# Authored AConfiguration qualifier subset

This dependency-free Rust component supplies a small subset of the
[NDK configuration API](https://developer.android.com/ndk/reference/group/configuration)
within an isolated synthetic guest. Its AConfiguration-shaped handles are
opaque generation tokens rather than actual Android objects. No caller
pointer is ever dereferenced, and stale/deleted handles cannot accidentally
change a reused slot.

Supported symbols: new, delete, copy, diff, and getter/setter pairs for
orientation (0–3), density (0–65535), and SDK version (0–65535). New snapshots
start with all qualifiers unset (0); copying preserves independent snapshots.
The diff uses the documented orientation, density and version bits.

There are 16 simultaneous snapshots. Allocation returns null when full;
a slot is retired rather than reuse its token generation on overflow.
Null, malformed or stale tokens return -1 from getters/diff and cause
no change when passed to void APIs. Invalid setter values leave the
snapshot unchanged. These are local safety policies, not documented
Android behavior for invalid inputs. Tokens are not authentication and
must not be dereferenced. Single-snapshot state updates use atomics;
multi-snapshot copy and diff observe independent snapshots, not a
transaction across objects.

The proof builds a synthetic libandroid.so with exactly ten exported
configuration symbols; an authored AArch64 harness has a real DT_NEEDED
entry and exercises the API against the pinned glibc fixture loader.
It is not a complete libandroid, Android resource resolver, actual
screen/device configuration or live AAssetManager binding. No locale,
external input, application package data, Bionic, system properties or
real game is used. Other APIs (including fromAssetManager and resource
matching) are deliberately not exported.

## Replay

```sh
cargo test --offline --locked --manifest-path compat/configuration/Cargo.toml
bash tools/configuration-probe/run-qemu-configuration-fixture.sh \
  "$scratch/qemu/usr/bin/qemu-aarch64" \
  "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc"
```

See [ELF](../translation-probe/README.md) and [JNI](../jni-probe/README.md)
for pinned toolchain setup. The fixture only executes original generated
code within the existing sandbox. All positive runs must match the
exact fixed marker; absence of the synthetic library must fail loading.
