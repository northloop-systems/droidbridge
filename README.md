# DroidBridge

DroidBridge is an early Linux compatibility project. The first compatibility target is
an offline Among Us practice session using your own Android package. This initial tool
only inspects a local archive and reports a candidate CPU compatibility path. It does
not install, run, translate, or patch Android apps.

## Try the inspector

On x86_64 Linux with procfs mounted and Rust 1.85 or newer:

```sh
cargo build --locked
cargo test --locked

./target/debug/droidbridge inspect /local/path/to/package.xapk
./target/debug/droidbridge plan /local/path/to/package.apkm
./target/debug/droidbridge plan /local/path/to/package.xapk --component /local/components/0.4.9+digitalis.8d41ecf7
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
- The planner prioritizes x86_64, then arm64-v8a if a candidate bridge layout was supplied.
  Exit status 2 means no plan; 1 means invalid arguments, input, or component layout.
- Only conventional, single-volume ZIP using store/deflate is supported. Limits include
  2 GiB per enclosing archive, 32,768 central entries, 16 MiB central directory, 48
  nested APKs, 64 MiB per inspected nested APK and 128 MiB cumulative expanded nested
  contents. The reader rejects unsafe paths, duplicate entries, and symlink/special or
  encrypted archive members, and ZIP extras which can override a path or the ZIP format.
  Inspect only trusted packages; this tool does not certify origin.

## Candidate runtime dependency

The candidate is [Droiduin v0.4.2](https://github.com/allenguarnes/droiduin/tree/0864e706308514430bcc1f1e632c313cb1fef3bc)
(Apache-2.0), an external replaceable adapter, not vendored or forked. Debian release
packaging and the optional ARM64 component are published separately by upstream. The
component version used in the plan is `0.4.9+digitalis.8d41ecf7`. The optional
`--component` argument checks the pinned directory name and a few ELF prefixes in
[the expected layout](https://github.com/allenguarnes/droiduin/blob/0864e706308514430bcc1f1e632c313cb1fef3bc/bridge/package.sh). It is **not** a checksum/signature verifier, installer, or proof
the component runs. Build or obtain the runtime through its official release process.

Before any real app compatibility claim, the next proof is an authored ARM64
JNI/asset/GLES fixture in isolated headless integration with network denied, pinned
runtime provenance, hard resource/time limits, and exact pixel readback. The first
game milestone is an offline practice scene with all original Unity asset splits,
no backend dependency, and no account or security checks bypassed. Do not commit
game binaries, proprietary assets, or account data.
