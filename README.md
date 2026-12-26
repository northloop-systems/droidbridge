# DroidBridge

DDB (DroidBridge) is an early Rust-first Linux compatibility project. The first compatibility target is
an offline Among Us practice session using your own Android package. This initial tool
only inspects a local archive and reports what a future runtime needs from the CPU and Android layers. It does
not install, run, translate, or patch Android apps.

## Try the inspector

On x86_64 Linux with procfs mounted and Rust 1.85 or newer:

```sh
cargo build --locked
cargo test --locked

./target/debug/droidbridge inspect /local/path/to/package.xapk
./target/debug/droidbridge plan /local/path/to/package.apkm
```

- Supports a single APK or an APKM/APKS/XAPK archive containing APKs. It reads local files,
  never extracts or modifies them, and neither the CLI nor its synthetic tests use a
  network or require Android SDK, a window, or game files.
- Matches observed native library names against short ELF headers and the APK ABI path.
  One candidate ABI must cover all observed names. The report does not prove ELF validity,
  dependencies, package identity, base/split relationships, Android signatures, or
  app compatibility. A managed-only result just reflects an observed DEX member.
- It can defer large APK splits without opening or decompressing them. It prints those
  splits, returns no complete plan while any split is deferred, and can show a tentative ABI
  when no base or recognized ABI split was deferred. Retain every original split for any future install.
  Bundles containing alternative variants with duplicate APK names or duplicate
  libraries are conservatively refused; the tool does not interpret bundle manifests.
- The planner prioritizes x86_64, then reports the need for an ARM64 translator.
  Exit status 2 means no complete candidate because of incomplete inspection, an unsupported ABI,
  or because Android CPU translation is required and not implemented; 1 means invalid arguments or input.
  Exit status 0 means classification only, not that the package can run.
- Only conventional, single-volume ZIP using store/deflate is supported. Limits include
  2 GiB per enclosing archive, 32,768 central entries, 16 MiB central directory, 48
  nested APKs, 64 MiB per inspected nested APK and 128 MiB cumulative expanded nested
  contents. The reader rejects unsafe paths, duplicate entries, and symlink/special or
  encrypted archive members, and ZIP extras which can override a path or the ZIP format.
  Inspect only trusted packages; this tool does not certify origin.

## Runtime direction

DDB owns APK loading, Android APIs, lifecycle, rendering, audio, and sandbox
integration. These services remain to be built. CPU translation is a separate,
replaceable capability. Droiduin is prior art and a comparative reference, not
a DDB runtime dependency.

The [synthetic CPU translation proof](tools/translation-probe/) exercises a real
AArch64 ELF call via QEMU Linux user-mode. It verified a JNI-shaped function call
and its linked dependency. A separate [JNI callback fixture](tools/jni-probe/)
verifies a non-null environment calls the Rust GetVersion slot. Neither test
proves a Java VM, a host-to-guest trampoline, Bionic, or a running Android app. The first game milestone is still offline Among Us practice with
all original splits after Android compatibility and resource isolation are
verified. Do not commit game binaries, proprietary assets, or account data.
