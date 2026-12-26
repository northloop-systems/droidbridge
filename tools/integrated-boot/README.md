# Integrated DDB headless boot/render fixture

This starts and renders one **authored, signed Android base and asset split**. It is not a generic
APK launcher or an Among Us result. The runner builds its own fixture; it accepts
no external APK input and never binds a user's library or home directory.

1. Android SDK tools compile the original fixture to DEX, link its manifest and
   default resources, package the six-byte palette and authored AArch64 JNI
   library, and sign the aligned APK with a new test key. The API-28 fixture is
   explicitly verified at the v2 verifier floor to exercise its v2 signature. The
   Rust profile helper consumes the separately verified single APK and its
   aapt2 report, enforcing the exact package, component and single native
   library. The helper itself is not a signer verifier. An authored
   assets-only configuration split with the same signed package/version and
   signer contains a separate startup sentinel. Both APKs are verified together
   again before the asset broker can accept messages on two scoped, inherited anonymous pipes.
2. The pinned dex2jvm tool receives the APK and DDB's type definitions, not the
   original app JVM classes. The separately isolated HotSpot boot process has
   only the translated JAR, DDB's Java API JAR, pinned-tool manifest/resources
   reports from the verified package, one scoped package asset channel, and an
   authored x86-64 JNI proxy. The Java and ARM64 processes each receive only
   their own dedicated request/reply pair, separate from JNI, frame, and audio
   traffic. No guest sees the original APKs or a staged palette.
   Both HotSpot bytecode verification and checked JNI are enabled. DDB calls the
   declared component factory, attaches Application, runs enabled local ContentProviders
   by descending initOrder, calls Application.onCreate, then starts the launcher
   Activity with a MAIN/LAUNCHER Intent and null saved state on a cold launch.
   These callbacks run on the prepared main Looper. Application posts a real
   queued callback checked before Activity.onCreate and reads the base package
   palette using a separate HandlerThread before exiting that worker.
   Providers see local PackageManager
   metadata and default resources from the same original signed package. The
   separately signed negative changes only manifest metadata (identical DEX,
   resource table, assets and ARM64 JNI bytes) and must refuse a required
   provider's startup before entering any Activity output path. Another separately
   verified APK declares no providers and inherits a launcher permission from
   Application; it is refused before startup. The standalone profile also
   rejects declarations requiring splits and launchers without explicit
   exported at target API 31 or higher.
3. The translated Activity's native call enters that proxy and a small Rust
   supervisor forwards the single request to a separately isolated QEMU
   AArch64 worker. That worker links the library extracted from the signed APK
   using the selected Bionic or glibc loader, calls the same JNI export, and forwards
   its GetVersion callback back to the live HotSpot JNI interface. The
   fixture ABI profile requires one callback returning JNI 21 and a guest
   result of 42. Removing the ARM64 library must produce guest exit 5 and no
   Activity frame.
4. The Activity opens the split-only sentinel and the base palette through the
   same adapter-backed AssetManager, then draws only after JNI succeeds.
   Java requires the root child `fixture` and its ordered children `palette.rgb`
   (base) and `signed-split.txt` (split). The signed ARM64 directory cursor
   returns EOF at the root (no direct regular files) and the two ordered
   file names in `fixture`.
   The module also checks independent cursors, EOF, rewind, mixed handle
   exhaustion, wrong-kind calls and stale tokens after slot reuse.
   A separately brokered base-only control must be refused before frame output;
   the host validates published drawing commands and checks every rasterized
   pixel. When the main loop completes, the managed owner closes the asset
   handles and client before the broker terminates.
5. The exact 3,072 RGBA bytes feed the separate isolated ARM64 native-services
   proof. It configures a DDB AConfiguration and ANativeWindow, calls the liblog
   discard shim, posts the frame, and returns it. The host requires byte equality
   with the selected image and expected SHA-256 on three actual posts.

With the optional [GLES mode](../gles-probe/README.md), the same signed
APK native call also draws an indexed color gradient with Mesa OpenGL ES 3 through DDB's
Bionic EGL/GLES shims, then explicitly tears down the pbuffer and context.
The resulting real readback, not the reference Canvas raster, is posted and
checked. Without that option this remains the software Canvas proof.

This is a fixed, authored test of a live Java-to-ARM64 call and callback, **not**
a generic JNI bridge or Android runtime. No GPU, window, network access to
either guest, ART or untrusted APK execution is involved. Bionic
mode uses the pinned official Android 14 linker and libc; the glibc comparison
uses the Linux loader. The two native fixture stages do not share guest
process state. No user game files
are extracted or loaded.

## Reproduce on a compatible Linux cloud system

For the complete headless session, use the [project-local bootstrap](../bootstrap/).
The manual invocation below also supports individual fixture modes.

Use the scratch-only toolchain from the [ELF fixture](../translation-probe/README.md)
and [JNI fixture](../jni-probe/README.md). An optional eleventh argument selects the [official, pinned ARM64 Bionic
fixture](../bionic-probe/README.md) for **both** the JNI and native-window
stages. It refuses wrong Bionic inputs rather than silently switching to
glibc. This pipeline uses OpenJDK 21 and
Android SDK Build-Tools 35.0.0 plus Android platform 35 revision 2. Use Google's
[SDK repository manifest](https://dl.google.com/android/repository/repository2-3.xml)
for archive provenance; the component hashes actually used are enforced by the
launcher. The downloaded SDK package archives independently matched their
published lengths and checksums.

The replaceable [Apache-2.0 dex2jvm](https://github.com/kksimp/dex2jvm/tree/6041373e6403cf4f742fd3198b8328c1bcc53b9b)
is the exact source commit `6041373e6403cf4f742fd3198b8328c1bcc53b9b` with tree
`20645e6eb3abfd208ac6e28a60ce0aada43d019e`. Build its main Java sources with
OpenJDK 21, copy `src/main/resources` into the classes, and create a JAR with
`--main-class io.github.kksimp.dex2jvm.Main --date=2026-01-01T00:00:00Z`.
The compiled JAR's hash is pinned in the test. It is neither vendored nor an
approved arbitrary-app runtime dependency. The fixture tests exercised only the
original authored APK during execution; the authorized read-only target
conversion census is distinct and does not prove host JVM linkage.

```sh
cargo build --locked --offline --manifest-path runtime/managed-fixture/Cargo.toml
cargo build --locked --offline --features nested-apk-stream --bin ddb-nested-apk-reader

DDB_SIGNED_ASSET_READER="$PWD/target/debug/ddb-nested-apk-reader" bash tools/integrated-boot/run-fixture.sh \
  runtime/managed-fixture/target/debug/ddb-managed-fixture \
  "$sdk/build-tools/35.0.0" "$sdk/platforms/android-35/android.jar" \
  "$scratch/dex2jvm.jar" "$scratch/new-output" \
  "$scratch/qemu/usr/bin/qemu-aarch64" "$scratch/cross/usr/aarch64-linux-gnu" \
  /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_toolchain/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
  "$rust_toolchain/bin/rustc" "$scratch/new-bionic-root" --gles
```

A pass leaves a signed synthetic APK, signature, translated-class and live-JNI receipts,
renderer commands, an offscreen PPM, separate Rust-raster and (when requested) GLES RGBA, and matching
native-post RGBA in the new output directory. All working keys/intermediate bytecode are temporary. No
generated output is committed. Separate parser policy checks on the generated
artifact:

```sh
bash tools/managed-boot/tests/startup-profile.sh "$sdk/build-tools/35.0.0" \
  "$scratch/new-output/synthetic-fixture.apk" "$JAVA_HOME"
```

The profiles deliberately resolve only bounded, default resources and local
nonexported startup providers, with no provider IPC, general PackageManager,
independent app classloader or full resource table emulation.
The fixture launcher still admits only the package it generated. For development,
run the same managed lifecycle with an authored in-memory backend on a Linux JVM
with user/network namespaces, without SDK, QEMU or a signed APK:

```sh
bash tools/managed-boot/tests/run-managed-process-contract.sh
```

## Persistent Activity and graphics session

Add `--interaction` after `--gles`. The signed interactive variant dispatches
normal Activity callbacks and uses one Bionic worker, HotSpot Activity and Mesa
EGL context across ten live JNI calls. The Java and Rust session boundaries
both reject touch input while paused. The backend renders four separate frames
responding to pointer down/move and configuration change, replaces the 32×24
pbuffer with a 40×30 surface on the same context, and retires the surface and
context on Activity destruction. The independent oracle checks every pixel.
The first and final frames are additionally posted through Bionic's
native-window service, with three bit-identical readbacks per size.

The Rust `RuntimeSession` owns valid lifecycle, surface and touch transitions;
the fixture protocol and native services execute the resulting fixed test
workload. On a transport or backend error the adapter aborts and does not
deliver incomplete session frames. This is headless and fixed-profile:
no general Android framework service, physical display, arbitrary game, or broad
GLES driver support is implied.

## Same-session offline OpenSL ES capture

Append `--audio` after `--gles --interaction` to test DDB's
[OpenSL ES ABI](../opensles-probe/README.md) in the same signed package/native
process as the real Activity and GLES session. Its ARM64 JNI library imports
`libOpenSLES.so`. The original arithmetic PCM is queued through native ABI
vtables, then the app thread runs an explicit safe-point tick. The Rust session
demultiplexes complete bounded audio records on the existing native pipe, ACKs
only accepted records, and rejects audio while paused or when no audio sink is
configured. The actual guest refill callbacks run after host acknowledgment.
The artifact is written only after the entire isolated package session succeeds.

The test verifies an exact 20 ms offline PCM16 WAV, present from real native
guest delivery, and retains all four graphics frames and both native-window
sizes. Missing OpenSL and an intentional host NACK both reject the application
session without a committed picture or WAV. Callback context remains alive
through the tick; the narrow adapter does not claim asynchronous audio,
callback-side destruction, actual speaker playback or an arbitrary game's
audio compatibility.
