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
./target/debug/droidbridge readiness /local/path/to/package.apkm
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

## Run the signed headless fixture

On a compatible x86_64 Linux host, run `bash tools/bootstrap/run.sh` to install
the pinned toolchain under `target/bootstrap/` and verify graphics, touch and
audio. See [host prerequisites and download provenance](tools/bootstrap/).

## Runtime direction

DDB owns package loading, Android API compatibility, Activity/input lifecycle,
graphics, audio and runtime isolation. CPU translation and managed-code execution
are replaceable. Droiduin is comparative prior art, not a DDB dependency.

The verified package-to-frame regression is one **authored, signed fixture**:
the package's DEX is translated for HotSpot, its Activity drives DDB's Rust
lifecycle/touch controller, and its JNI module runs under official Bionic
through an isolated ARM64 worker. Actual EGL/GLES rendering, frame readback and
native-window posting are verified headlessly. It can pause and ignore input,
resume, replace its rendering surface while preserving the context, and
destroy the session. See [the integrated fixture](tools/integrated-boot/) for
reproduction. No released Android app is supported by this proof.

`readiness` gives the observed ABI, deferred splits and production launch gates.
It remains read-only and exits 2 while no app backend is admitted. Unlike
`plan`, it never interprets a complete ABI classification as readiness.
See [application runtime and first-game gates](docs/application-runtime.md).

The first game milestone remains offline Among Us practice with original
verified splits. No game files, proprietary assets or account data belong in
the repository.
