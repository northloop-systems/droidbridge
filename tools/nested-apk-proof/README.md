# Signed nested APK range access

The optional Linux `nested-apk-stream` feature gives DDB a bounded,
seekable view of one exact APK entry in a local bundle. A source can be
stored or raw-deflated. This feature uses the installed zlib ABI (tested
with zlib 1.3.1) and the existing bounded ZIP directory parser. The
default inspector still builds without the optional zlib link.

- Before publishing the view, validate the exact expanded length,
  compressed end and CRC across the entire declared ZIP member.
- For raw Deflate, record restart checkpoints only at real nonfinal
  block boundaries, including the logical compressed offset, leftover
  bits, expanded offset and at most 32 KiB of decoder window. The
  [zlib block/restart API](https://www.zlib.net/manual.html) is the
  source of these semantics.
- Cap indexing at 513 checkpoints, require a restart within 64 MiB,
  use two checkpoint-aligned pages capped at 8 MiB each, and cap
  decompressed replay to 5 × entry length plus 128 MiB. A straight
  single pass does not reopen the previous checkpoint for every page.
- The [official Android APK verifier](https://android.googlesource.com/platform/tools/apksig/)
  reads this seekable source, checks the original APK signatures, and
  requires one real v2/v3 signer with an identical certificate across
  the selected set. The outer ZIP CRC is only an integrity check, not
  an APK signature.
- The trusted verifier can switch its final authenticated APK view
  irreversibly to an asset-only protocol after all selected signers
  agree. The Rust asset index has exact relative names and finite
  handles; each stream has an immutable size and at most 128 KiB per
  read. Missing files are not guessed. There are no expanded APKs,
  arbitrary host files, or extracted asset files.
- Package membership, manifest and split-set validation are still
  separate installer gates. No Android application is installed,
  verified for runtime linkage, or executed by this tool. The
  asset-only broker is not yet wired into the production managed
  AssetManager or guest NDK API for arbitrary apps.

The reviewed original Among Us bundle diagnostic verified the base,
ARM64 and Unity data APK entries with v2 and v3 and one matching
certificate. The last entry measured 1,094,311,092 expanded bytes,
737,081,508 compressed bytes, 257 restart points and 8 MiB of retained
restart dictionaries. The successful signature pass used roughly
14.66 MB of cached payload/dictionary and 3.285 GB of total replay
within the unchanged cap, with zero expanded disk bytes. The same
authenticated view admitted a 478-file asset catalog. These are
read-only integrity and asset-index observations, not boot, asset
consumption in the game or offline-practice claims.

## Authored checks

The trusted reader is built from this checkout without installing
anything. Select pinned Build-Tools 35.0.0 and Android platform 35
from the [integrated fixture tooling](../integrated-boot/README.md).

```sh
cargo test --locked --offline --features nested-apk-stream \\
  --test nested_apk --test packaged_assets
cargo build --locked --offline --features nested-apk-stream \\
  --bin ddb-nested-apk-reader
bash tools/nested-apk-proof/run-authored.sh target/debug/ddb-nested-apk-reader \\
  "$sdk/build-tools/35.0.0" "$sdk/platforms/android-35/android.jar"
```

The full authored run creates temporary signed base and compressed
split packages, proves sequential and real signed random access,
streams the deterministic asset and independently compares its digest.
It rejects altered signed bytes and separately valid but mismatched
certificates. Only the generated APKs, signing keys and fixture source
are used in this run; none are retained. Keep the Linux cloud disk
reserve at least 2 GiB. Java/signature parsing and the Rust reader run
headless in a separate no-egress namespace with resource limits and a
single immutable local input mount.

## Signed install asset service

`SignedAssetService` keeps every APK view open across official v2/v3 signature
verification, install identity admission, and asset-only delivery. There is no
raw package access on either guest-facing pipe. The trusted installer must own
one read-only (`0400`) immutable bundle snapshot inside a private `0700`
directory, and give the exact member names, expected signed package name and
selected CPU ABI. Neither game bytes nor the bundle pathname are exposed to
the guest. The Android manifest parser reads only bounded binary XML from the
verified view, checks Android framework resource IDs and typed attributes, and
rejects unsupported structures. The identity gate refuses mixed signers,
packages, versions, major versions, duplicate roles/names, missing/cyclic
feature dependencies, missing required types or selected ABI, incompatible
native ELF headers, and asset overlays. It does not claim to install Android
resources, resolve package services, load ELF libraries, or initialize an app.

Before spawn the trusted supervisor creates two separate duplex IPC pairs
(four anonymous Linux pipes; no socket or listener), hands the broker just
its four direction-specific ends, and supplies each isolated guest just its
own two complementary ends. Nothing is accessed by host filename or mounted
from the snapshot. The broker owns FD 3 JVM request-read / FD 4 JVM reply-write,
FD 5 native request-read / FD 6 native reply-write. Each guest owns FD 3
request-write / FD 4 reply-read. Verify these directions and distinct
descriptors at spawn; close every unrelated endpoint before starting guest code.
The two dedicated asset handlers run independently of the JNI protocol;
application providers can read assets before JNI initialization without waiting
for the main JNI supervisor loop. Broker stdout is a single trusted readiness
line; broker stdin is the parent lease. The parent must impose a bounded wall
clock, keep the lease through guest execution, and refuse to publish any result
on either asset worker error, unacknowledged active-peer close, or absent
readiness. No general-purpose IPC, pathname or arbitrary FD access is offered.

Wire protocol (big endian): the client expects `DDBAST02` only after
admission; the exact inherited pipe is the capability. Opcodes are 0 end session, 1 open, 2 read-at, 3 close, 4 list. Paths use u16
length + strict normalized UTF-8; open returns u32 handle (zero = missing)
and u64 byte length for a nonzero handle. Read sends u32 handle, u64 offset,
u32 length and returns u32 count followed by that many bytes; count zero is
EOF or a zero-length read. Close sends u32 handle and returns byte 1. List
returns u32 child count (all ones = missing) and length-prefixed child names.
Directory open (5) takes the same path as list, including the empty root,
and returns a u32 cursor ID (zero for missing or a file). Unlike Java list (4),
the native cursor emits only direct regular file basenames; a directory with no
direct files yields EOF, including after rewind. Both views retain the
verified catalog’s deterministic order. Next (6), rewind
(7) and directory close (8) take that ID on the originating pipe. Next returns
one u16-length UTF-8 immediate child in Java list order, with zero length
at EOF until rewind. Rewind and close acknowledge with byte 1. Cursors
share the four file permits and iterate the admitted catalog without copying
a listing. The inherited AAsset ABI keeps a separate NUL-terminated name
per slot, valid until the next operation on that directory or detach.
The original file-only callback ABI remains unchanged.
End session revokes outstanding handles before ACK byte 1. The other peer
never inherits them. An untouched optional peer may close by EOF; a used peer
must explicitly end/ack, even though opening Linux proc descriptors in the
managed process leaves the original ends alive until process exit. Requests
after END are not routed. Malformed input or truncated active IPC fails the
broker outcome and releases scoped resources. No path fallback, overlays, content resolver, arbitrary file access,
FDs or mmap.

Limits: two simultaneous peers, four aggregate handles, at most 128 KiB
per read/list, assets at most 128 MiB per open, bounded merged catalog,
and cumulative request and work budgets. Open reserves expanded and
compressed size plus the remaining outer replay envelope before CRC decoding.
Read reserves requested size, maximum inner replay, and the remaining outer
replay envelope, then settles against measured work *before* returning any
payload. The existing raw Deflate per-view caps remain unchanged.

Compile host-only helper classes using the pinned `apksigner.jar`:

    javac -cp "$SDK/lib/apksigner.jar" -d "$HOST_CLASSES" \
      tools/nested-apk-proof/src/{InstallIdentity,VerifyNestedApk,SignedAssetService}.java
    # From the trusted parent wrapper, after assigning exactly the four pipe FDs.
    java -cp "$HOST_CLASSES:$SDK/lib/apksigner.jar" SignedAssetService --pipes \
      "$TRUSTED_READER" "$PRIVATE_BUNDLE" org.example.app arm64-v8a \
      base.apk data.apk config.arm64_v8a.apk

The Android-facing Java adapter is `ddb.assets.PipeAssetBackend` (JDK 21).
The no_std native side is `compat/assets-abi/src/inherited_pipe.rs`, linked
into the trusted ARM64/Bionic runtime. It must be attached to the runtime's
actual Java AssetManager identity, not a fabricated JNI reference. The
standalone host ABI fixture tests only a scoped witness identity.

Standalone authored package regression (not a real Android Activity launch):

    cargo build --locked --features nested-apk-stream --bin ddb-nested-apk-reader
    tools/nested-apk-proof/run-signed-asset-service.sh \
      target/debug/ddb-nested-apk-reader "$SDK" "$ANDROID_JAR"

It signs a base, split-only data, and a read-only ARM ABI header witness with
official tooling; checks actual Java AssetManager and host-native Rust AAsset
reads; streams a 40 MiB split asset with exact SHA-256; and covers refusal of
invalid split identity, conflicting assets, and tampered signatures before
endpoint publication. Both test peers use inherited anonymous pipes. It makes no network connection.
