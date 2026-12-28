# Managed app storage

Run on Linux with JDK 21 on PATH, Android build tools 35.0.0, platform 35
and dex2jvm built from the [integrated fixture's source revision](../../../../tools/integrated-boot/README.md).

```sh
unshare -Urn -- runtime/android/tests/storage/run.sh \
  "$sdk/build-tools/35.0.0" "$sdk/platforms/android-35/android.jar" "$scratch/dex2jvm.jar"
```

Use trusted local tools. This builds only the adjacent authored Activity against
the Android SDK, generates an ephemeral signing key, verifies the signed APK,
and converts its DEX. Only the compatibility and translated jars enter the two
fresh JVMs. Both parse the signed package's manifest and resources and run
through ManagedProcess. The runner checks disk state after each teardown.
The access-denied diagnostic in the unit test is intentional.

## Storage contract

The host selects an existing trusted parent for the private root with
`-Dddb.dataRoot=/absolute/path/to/data` (default `~/.droidbridge`).
Each admitted package has its own files, cache and shared_prefs directories.
Directories require 0700 and managed files require 0600. Invalid names, unsafe
entries and unsupported modes fail. Cache can be evicted between launches.
The host owns eviction and removal on uninstall. Use a persistent writable
mount in a sandbox and a separate root per trust domain. A package name alone
doesn't authenticate updates. These Java APIs cannot sandbox arbitrary JVM
file access or defend against hostile concurrent mutations by the same Unix user.

Output becomes visible on successful close after sync and atomic rename.
Append starts from a snapshot at open. Serialize writers to the same file.
Unclosed managed output is discarded at orderly process teardown. A hard
kill can leave private temporary files. Atomic replacement does not guarantee
directory durability after power loss.

Preferences are shared per name within the process. Editors merge into the
latest in-memory snapshot. apply queues disk work, commit waits for ordered
writes and reports its own result, and teardown drains the queue. Failed
writes leave in-memory changes visible. Clear notifications use the Android
11+ null key convention. The private typed format does not import Android XML.
Concurrent processes sharing one package are unsupported.
