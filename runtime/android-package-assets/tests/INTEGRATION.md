# Managed Android AssetManager range contract

Compile only the new production sources here for the host compatibility JAR:

- `runtime/android-package-assets/src/ddb/assets/AssetBackend.java`
- `runtime/android-package-assets/src/android/content/res/AssetManager.java`

Exclude the old `tools/managed-boot/api/android/content/res/AssetManager.java`
fixture-palette shim to avoid duplicate class definitions. Application DEX still
compiles against the official Android SDK. The managed host injects one
`new AssetManager(verifiedApplicationAssetBackend)` before Application/provider/
Activity attachment and calls `close()` during actual managed process teardown.
No byte-array palette constructor or implicit host path lookup remains.

`AssetBackend` is owned exclusively by that manager for the verified package
lifetime. Its implementations must not reenter the manager, return a mutable
length or reuse a currently open handle. A returned `AssetFile` owns a distinct
broker handle: `length()` gives the immutable logical size, `readAt(offset,
destination, off, len)` reads only that destination region, and `close()`
idempotently relinquishes the file. Positive short counts (e.g. a compressed
archive range/page boundary) are valid. A nonempty read before advertised EOF
must return 1..len or throw; zero is reserved for zero length and -1 for true
EOF. The Java stream never invokes the backend at EOF or for an empty read and
never requests more than `AssetBackend.MAX_READ_BYTES` = 128 KiB or more than
the logical remaining bytes. The backend must verify the requested range and
write only the provided destination slice; callers must discard destination
contents from an exception. A checked/runtime range error or contradictory
count closes that stream and surfaces an IOException instead of fabricating
bytes or advancing its cursor.

Every open has independent cursor, mark and ownership. Cursor/skip/mark-reset
are logical 64-bit offsets and never preload or materialize the whole file.
A single bulk read can return a short positive count; callers loop normally.
`available()` saturates at Integer.MAX_VALUE. Mark starts at zero and resetting
can seek beyond the mark read limit because the asset is read-at backed. All
four Android ACCESS_* modes are accepted as hints; even ACCESS_BUFFER uses
bounded ranges, not a native mapping/full copy.

Open/list require exact relative ZIP names: no absolute path, empty interior
segment, dot/dotdot, backslash, colon/URI schemes, control character or malformed
Unicode pair. Unicode and literal percent spelling are preserved, with no URI
decoding, path normalization into a different key, or host filesystem access.
Root listing is the empty string, existing empty directory gives empty array;
missing/non-directory is FileNotFoundException. Backend provides immediate
children only, no duplicate or malformed names; Java validates and sorts exact
child names by String order. Defensive bounds: 4096 UTF-16 path chars, 16384 list
entries / 1 Mi UTF-16 chars, 1024 simultaneous handles. An exceeded bound fails
closed, never truncates a listing or hints at success.

Manager and child range/open/list/close operations serialize on one private
lifetime monitor. Explicit child close releases only its own handle once.
Manager close invalidates and closes all remaining child streams, then closes
the backend exactly once, including when a child close throws IOException or
RuntimeException. This is DDB's host-managed application teardown scope, not
Android native reference-counting after AssetManager.close. Because Android's
AssetManager.close has no checked exception, teardown failures are
UncheckedIOException with other failures suppressed; ordinary stream close
throws IOException. Repeated closes don't call the backend again.

Unsupported Android FD/mapping/Parcel/XML parser/resource locale APIs are not
pretended or stubbed: the missing methods/types fail linkage rather than
accessing an arbitrary host asset. URI/host-root paths are rejected before the
backend. The backend is a verified package namespace, not a security sandbox
against arbitrary Java reflection or native code.

Actual signed-archive asset access and cross-split integrity are the
integrator's broker responsibility. This module does not claim any package or
game launch. The owned tests run real Java InputStreams over authored
range-backed virtual files (including >8 GiB logical assets without allocated
payload), exact path and list cases, 128 KiB bound, positive partial range
reads, resource fault/tear-down and two real Java threads:

```sh
bash runtime/android-package-assets/tests/run-asset-contract.sh
```
