# DroidBridge

DroidBridge runs Android apps on x86-64 Linux, without a virtual machine or an
Android system image. It converts the app's Java code for a normal Java runtime,
runs its ARM64 code with QEMU's user-mode emulation, and implements the Android
services in between: activities, resources, graphics (OpenGL ES), sound, input
assets and the clipboard. The Java side, the ARM64 side and the window each run in a sandbox.
An app gets the clipboard, or changes it, only in the seconds after you clicked or typed in its window.

The aim is to run any app. **Today it starts games made with Unity (IL2CPP, ARM64)**,
and even those may need something it does not have yet; it then says what is
missing. It does not run other apps, or ones that keep data in an `.obb` file.

It contains nothing for particular apps. A program built on it can pass options
and [patches](docs/patches.md) for its app, which can change any file in it.

## Use

Unpack a release and run:

    bin/droidbridge open game.xapk

This takes an `.apk`, `.apkm`, `.apks` or `.xapk` file, checks its signatures,
prepares it once and starts it. An app has no network unless you name its servers
with `--host`. `bin/droidbridge --help` lists everything, including the separate
steps `unpack`, `prepare` and `run` for programs that use DroidBridge. It needs
`bwrap` (bubblewrap), `prlimit`, `setpriv` and `taskset` (util-linux).

`droidbridge inspect|plan FILE` only look at a file and report which
kinds of code it contains.

## License

[MIT](LICENSE). Releases also contain other programs, such as QEMU and OpenJDK,
under [their own licenses](THIRD_PARTY.md). None of this covers the apps you run.

## Source

| Place | Contents |
| --- | --- |
| `src` | the `droidbridge` program; `src/launcher` prepares and runs apps |
| `runtime/bridge` | connects the Java side with the ARM64 side (JNI) |
| `runtime/calls` | the next version of that, which passes every call on to the real Java. Not used yet, unless `DDB_CALLS` is set |
| `runtime/android` | Android's Java classes, as far as they are implemented |
| `runtime/graphics` | OpenGL ES and the window |
| `runtime/packages` | signature checks and access to the APKs |
| `compat` | Android's native libraries |
| `tools` | building, releasing and testing |

`tools/bootstrap/run.sh` fetches the pinned tools into `target/bootstrap`
([requirements](tools/bootstrap/)). After that,
`tools/runtime-release` builds the archive; its `src/main.rs` names what it needs.

    cargo test --workspace --locked
    DDB_APKSIG=apksig-8.7.3.jar runtime/test-java.sh

No app, game file or account data belongs in this repository.
