# Headless signed fixture bootstrap

From the repository root on x86_64 Linux, run as your regular user

```sh
bash tools/bootstrap/run.sh
```

This downloads dependencies, builds both locked Rust helpers and runs the
[existing signed fixture](../integrated-boot/) with Bionic and
`--gles --interaction --audio`. No external APK, display, GPU, sound device,
Android SDK installation, rustup, sudo or system package changes are needed.
Use the Google downloads only under their [applicable terms](https://developer.android.com/studio/terms).
Keep the cache private. Do not publish its contents.

## Host prerequisites

- Bash, GNU coreutils, findutils, curl with HTTPS certificates, tar, xz,
  unzip, gzip, dpkg-deb, e2fsprogs debugfs, binutils, a working host C
  linker via cc, Python 3 and util-linux.
- Bubblewrap and permission to create unprivileged user and network
  namespaces. The script tests these before downloading. There is no
  unsandboxed fallback.
- OpenJDK 21 with javac, jar and keytool. The default is
  `/usr/lib/jvm/java-21-openjdk-amd64`. Set `DDB_JDK` to another absolute
  JDK directory if necessary. Tested with Ubuntu OpenJDK 21.0.13.1.
- A recent glibc Linux host with the shared library dependencies of the
  Debian 13 LLVM package, Mesa EGL/GLES and llvmpipe. Tested on Ubuntu 26.04.
  Allow several GiB of free space on an executable filesystem.

## Inputs and verification

[sha256.lock](sha256.lock) records the exact HTTPS URLs and SHA-256 values.
The script checks every download before caching it and rechecks cached bytes
before extraction. Only listed inputs enter the staging directory.

- [Rust 1.85.1 release manifest](https://static.rust-lang.org/dist/channel-rust-1.85.1.toml)
  provides the xz checksums for rustc (including rust-lld), Cargo and the
  x86_64-unknown-linux-gnu and aarch64-linux-android standard libraries.
  The component installers use a private prefix with ldconfig disabled.
- Debian's official pool supplies the [QEMU and ARM64 glibc packages](../translation-probe/),
  [libllvm19](https://packages.debian.org/trixie/amd64/libllvm19/download)
  and [libxml2](https://packages.debian.org/trixie/amd64/libxml2/download).
  Only dpkg-deb extraction runs. The private library path applies to the fixture
  invocation and its LLVM check.
- The [Bionic preparer](../bionic-probe/) extracts and verifies the Android 14
  runtime and retains its notice. Gitiles checksums in the lock cover decoded
  APEX and NDK r26 API 34 startup objects.
- Google's [SDK repository](https://dl.google.com/android/repository/repository2-3.xml)
  lists Build-Tools 35.0.0 for Linux and Platform 35 revision 2. The locked
  ZIPs matched Google's sizes and SHA-1 values. The runner separately checks
  individual tools and android.jar.
- [dex2jvm source](https://github.com/kksimp/dex2jvm/tree/6041373e6403cf4f742fd3198b8328c1bcc53b9b)
  comes from GitHub's archive of the pinned commit. The build fixes entry
  dates and normalizes the generated Created-By field to the reference
  Debian build string regardless of host vendor. A different JAR hash fails
  before translation. The runner's original pins remain in force.
- Cargo uses the two committed lockfiles and their registry checksums.
  The first build needs crates.io access in addition to the URLs in the lock.

## Cache and results

Everything persistent goes under the ignored `target/bootstrap/` directory.
The script serializes runs, reuses `downloads/` and Cargo's local cache,
and rebuilds `install/` from verified inputs on each run. Existing cache paths
must be real, owned directories/files, not symlinks or group/other writable.
In particular, if an existing owned Cargo `target/` directory is group-writable,
bootstrap refuses it rather than altering its permissions; if desired, the
owner can remove group/other write permission explicitly (e.g. `chmod go-w target`).
The cache lock is opened without truncation and existing download bytes are
never trusted without the locked digest. Run the lightweight cache refusal
tests without downloading any toolchain:

```sh
bash tools/bootstrap/tests/cache-safety.sh
```

 A successful run
prints a new `result-*/` directory containing signed fixture APK, receipts,
frames, audio and native readbacks. The test creates a fresh signing key,
so signed APK bytes vary. The frame and audio checks are deterministic.

To repeat the cold start, move the entire cache aside before running again.
On a checksum error, remove only the named corrupt cached download and retry.
If an exact URL is unavailable or its contents have changed, the bootstrap
fails. Do not substitute a newer version or bypass a runner check.
