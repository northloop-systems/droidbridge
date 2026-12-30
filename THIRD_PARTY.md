# Other people's work

DroidBridge's own code is under the [MIT license](LICENSE). A release also
contains these programs and libraries, which keep their own licenses. In a
release, their texts are in the folder `licenses` unless the table says otherwise.

| Part | In a release | Version | License | Texts |
| --- | --- | --- | --- | --- |
| [QEMU](https://www.qemu.org) from Debian, with [these changes](tools/qemu/faster.patch) | `bin/qemu-aarch64` | 10.0.13+ds-0+deb13u1 | GPL-2.0, parts under compatible licenses | `qemu/`, `GPL-2.txt` |
| GLib, glibc, libgcc, sysprof and zlib, inside QEMU | `bin/qemu-aarch64` | see `sources.lock` | BSD, LGPL-2.1-or-later, GPL-3.0 with the GCC runtime exception, zlib | `qemu/`, `LGPL-2.1.txt`, `GPL-3.txt` |
| [Eclipse Temurin](https://adoptium.net) (OpenJDK), reduced with jlink | `jre` | 21.0.13.1+2 | GPL-2.0 with the Classpath exception | `jre/legal` |
| Android's C library and linker | `bionic` | Android 14 | Apache-2.0, BSD and others | `bionic/NOTICE.html.gz` |
| [aapt2](https://maven.google.com/web/index.html#com.android.tools.build:aapt2) | `aapt/aapt2` | 8.7.3-12006047 | Apache-2.0 | `aapt/NOTICE` |
| [apksig](https://maven.google.com/web/index.html#com.android.tools.build:apksig) | `java/apksig.jar` | 8.7.3 | Apache-2.0 | `Apache-2.0.txt` |
| [Android's list of public classes](https://android.googlesource.com/platform/prebuilts/sdk/+/refs/heads/main/35/public/api/android.txt), from which the build makes classes that do nothing | `java/compat.jar` | Android 15 | Apache-2.0 | `Apache-2.0.txt` |
| [dex2jvm](https://github.com/kksimp/dex2jvm) | `java/dex2jvm.jar` | commit 6041373 | Apache-2.0 | `dex2jvm/`, `Apache-2.0.txt` |
| Rust's standard library and the crates in `Cargo.lock` | `bin`, `ndk`, `runtime` | see `rust.txt` | MIT, Apache-2.0, BSD, Zlib | `rust.txt` |

QEMU, Java, aapt2 and dex2jvm run as separate programs. Only QEMU is changed.

## Source code

The source code of QEMU and of its changes, of the libraries inside it, and of Java is published with
DroidBridge's [releases](https://github.com/northloop-systems/droidbridge/releases),
as `droidbridge-sources-….tar`. Its contents are listed in
[sources.lock](tools/runtime-release/sources.lock), also with their original addresses.

## Apps

The license does not cover the apps that you run, nor the names, pictures and
other work of their makers. DroidBridge contains no app.
