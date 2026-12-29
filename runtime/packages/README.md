# Checking an app's APKs

An app comes as a bundle, which is a ZIP file with its APKs in it. Nothing of it is used
before the APKs were checked, and what was checked is what is used: no APK is ever
unpacked to a place where it could change in between.

| | |
| --- | --- |
| `reader.rs` | a program that reads one APK inside the bundle, also if it is compressed there |
| `ApkReader` | talks to it |
| `ApkSignature` | checks who signed the APK, with [Android's own code](https://android.googlesource.com/platform/tools/apksig/) |
| `BinaryXml`, `InstallIdentity` | read the manifest, and check that the APKs belong together |
| `Admission` | does all of this for each APK, in the right order |
| `StageInstalledNative`, `ElfLibrary` | put the ARM64 libraries where QEMU can load them |
| `SignedAssetService`, `AssetCatalog`, `AssetSession` | give the running app its assets |
| `ApkSign` | says who signed an APK, and signs a patched one again |

The reader keeps a copy of the decoder for every 4 MiB of a compressed APK, so that it can
go back without starting again. How much it may decompress again has a limit.

## What is checked

- The bundle is a file that cannot be written (`0400`), in a folder of this user alone (`0700`).
- Each APK is signed in version 2 or 3 of Android's signature, which cover the whole file, by
  the one signer that the launcher knows for this app.
- All have the same package and version. There is one base, no split twice, everything that
  the manifests ask for is there, and there are libraries for ARM64. Those for other processors are left out.
- An APK with only assets may be larger than one with code.
- No asset is in two APKs, and each library that the app starts with has all that it needs.

## Commands

    StageInstalledNative [--dynamic-module=LIBRARY ...] READER BUNDLE PACKAGE SIGNER ENTRY STAGE APK...
    SignedAssetService READER BUNDLE PACKAGE SIGNER APK...
    ApkSign signer APK
    ApkSign sign KEYSTORE PASSWORD ALIAS APK...

`SIGNER` is the SHA-256 of the certificate, and `APK` the name of one in the bundle, the
base first. `StageInstalledNative` prints `DDB runtime dependency: NAME` for each library of
Android that the app needs.

## The asset service

`SignedAssetService` runs next to the app, in a process of its own. It has four pipes: the
Java side asks on 3 and is answered on 4, the ARM64 side on 5 and 6. Neither can reach the
bundle or name a file outside of the assets. The service prints `DDB signed asset service
ready` when it is, and ends when its input does.

All numbers are big-endian, and texts are UTF-8 with their length before them as a `u16`.
The service begins with `DDBAST02`. Then each request is a byte, and what it needs:

| Request | With | Answer |
| --- | --- | --- |
| 0 end | | `1`, after closing everything that is open |
| 1 open | path | `u32` file, 0 if there is none, or else its length as a `u64` too |
| 2 read | `u32` file, `u64` from, `u32` count | `u32` count and the bytes, at least one, or 0 at the end |
| 3 close | `u32` file | `1` |
| 4 list | path | `u32` count and the names, or -1 if it is no folder |
| 5 open folder | path | `u32` folder, 0 if there is none |
| 6 next | `u32` folder | the name of its next file, empty at the end |
| 7 rewind | `u32` folder | `1` |
| 8 close folder | `u32` folder | `1` |

A list has files and folders, while an open folder only gives its files, as Android's
`AAssetDir` does. Paths are relative, without `.` and `..`. The first wrong request ends the
service, and with it the app.

Both sides together can have 4 files and folders open, read 128 KiB at once, and use assets
of up to 256 MiB. There also is a limit for the number of requests and for how much is read
and decompressed in all.

The Java client is `ddb.assets` in `runtime/android`, the other is `compat/android/src/broker.rs`.

## Tests

`runtime/test-java.sh` makes small APKs, signs them for real and uses all of this on them.
`cargo test --test nested_apk --test packaged_assets --test reader` tests the reader.
