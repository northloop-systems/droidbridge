# The tools that a release is built with

From the repository, on x86_64 Linux and as a normal user:

```sh
bash tools/bootstrap/run.sh
```

This downloads the tools and Android's own libraries into `target/bootstrap/install`.
It changes nothing outside `target`. Use the Google downloads only under their
[terms](https://developer.android.com/studio/terms), and do not publish them.

## What it needs

- Bash, coreutils, findutils, curl, tar, xz, unzip, gzip, dpkg-deb, debugfs (e2fsprogs)
  and util-linux.
- Permission to make user and network namespaces with `unshare`. Some steps run
  without a network.
- OpenJDK 21 with javac and jar, in `/usr/lib/jvm/java-21-openjdk-amd64` or the folder
  that `DDB_JDK` names.
- A few GiB of space.

## Inputs and verification

[sha256.lock](sha256.lock) records the exact HTTPS URLs and SHA-256 values.
The script checks every download before caching it and rechecks cached bytes
before extraction. Only listed inputs enter the staging directory.

- [Rust 1.85.1 release manifest](https://static.rust-lang.org/dist/channel-rust-1.85.1.toml)
  provides the xz checksums for rustc (including rust-lld), Cargo and the
  x86_64-unknown-linux-gnu and aarch64-linux-android standard libraries.
  The component installers use a private prefix with ldconfig disabled.
- Debian's official pool supplies QEMU, which is only extracted.
- The [Bionic preparer](../bionic/) extracts and verifies the Android 14
  runtime and retains its notice. Gitiles checksums in the lock cover decoded
  APEX and NDK r26 API 34 startup objects.
- Google's [SDK repository](https://dl.google.com/android/repository/repository2-3.xml)
  lists Build-Tools 35.0.0 for Linux and Platform 35 revision 2. The locked
  ZIPs matched Google's sizes and SHA-1 values. Only
  `runtime/packages/run-signed-asset-service.sh` uses them.
- [dex2jvm source](https://github.com/kksimp/dex2jvm/tree/6041373e6403cf4f742fd3198b8328c1bcc53b9b)
  comes from GitHub's archive of the pinned commit. The build fixes entry
  dates and normalizes the generated Created-By field to the reference
  Debian build string regardless of host vendor. A different JAR hash fails
  the script.

## Cache and results

Everything persistent goes under the ignored `target/bootstrap/` directory.
The script serializes runs, reuses `downloads/`
and rebuilds `install/` from verified inputs on each run. Existing cache paths
must be real, owned directories/files, not symlinks or group/other writable.
If `target` is group-writable, the script stops. `chmod go-w target` allows it.
The cache lock is opened without truncation and existing download bytes are
never trusted without the locked digest. Run the lightweight cache refusal
tests without downloading any toolchain:

```sh
bash tools/bootstrap/tests/cache-safety.sh
```

To repeat the cold start, move the entire cache aside before running again.
On a checksum error, remove only the named corrupt cached download and retry.
If an exact URL is unavailable or its contents have changed, the bootstrap
fails. Do not substitute a newer version or bypass a check.
