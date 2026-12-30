# QEMU, made faster for games

QEMU runs an app's ARM64 code. DroidBridge builds it from Debian's source code with
[faster.patch](faster.patch), which explains itself at the top. With that and the options
in [run.rs](../../src/launcher/run.rs), the main thread of a Unity game needs about half
as many instructions for a picture.

```sh
bash tools/qemu/build.sh FOLDER_WITH_DOWNLOADS NEW_FILE
bash tools/qemu/check.sh RUSTC LLD QEMU BIONIC
```

[The bootstrap](../bootstrap/) does both. The build:

- takes only what [inputs.lock](inputs.lock) lists: QEMU's source code, and the packages of
  a small Debian with the compiler and the libraries, as they were on 2026-12-30;
- runs in a sandbox with that Debian and without the internet;
- tests QEMU's arithmetic, in all rounding modes, with QEMU's own `fp-test`;
- runs at most 8 compilers at once, so that the computer stays usable;

`check.c` replaces code that has already run, which the faster jumps must notice.

After a change, put the new file's SHA-256 into [compat/build.sh](../../compat/build.sh). If
the source code or the libraries change, update
[sources.lock](../runtime-release/sources.lock) as well.
