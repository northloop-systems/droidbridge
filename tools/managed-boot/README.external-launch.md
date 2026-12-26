# Launch a separately built signed developer APK

This entrypoint takes an **already built, developer-owned, explicitly admitted**
APK set, not the generated JNI/Unity proof. Pin one known signing certificate
from your own build, the expected package, and the selected base + up to
seven assets-only splits. Supply the pinned SDK/JDK/DEX translator and the
repository's built reader/renderer using existing headless tooling.

```sh
bash tools/managed-boot/run-signed-apk.sh \
    SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR \
    DDB_NESTED_APK_READER DDB_MANAGED_FIXTURE \
    EXPECTED_PACKAGE EXPECTED_CERT_SHA256 NEW_OUTPUT_DIR BASE_APK [ASSET_SPLIT_APK ...]
```

Both APK v2 and v3 signatures and the explicit cert pin must pass on the
private copies. The separate signed asset broker checks the exact selected
members, package/version/split closure and signer agreement again before
starting the guest. Base DEX must translate to its exact JVM class inventory.
A separate app classloader and the existing isolated JVM child launch the
manifest's sole enabled MAIN/LAUNCHER Activity, with startup Application,
providers, permissions and real assets; neither guest sees the source APKs.
A failed signature, split, translation, lifecycle or renderer publishes no
output. Only a completed bounded 32×24 software Canvas frame and translated
class inventory are published. Package storage is disposable for this initial
one-launch CLI; it does not mount existing user data.

The default launch lane refuses native modules and DEX native declarations
with the actual method descriptor. An explicit, separate installed-native
profile accepts one developer-owned ARM64 entry module in the base APK,
supported static scalar declarations `()I`, `(I)I`, `()V` on the admitted
Activity, and separately built trusted runtime tools. The admitted methods
are registered by the actual Bionic/QEMU module through JNI_OnLoad and their
scalar results reach the real Activity. The guest receives no original APK,
and only verified module bytes under a private staging filename. The ARM64
guest must terminate successfully before frame publication.

```sh
bash tools/live-jni-bridge/build-installed-native.sh CROSS LIBLLVM LLD RUSTC RUNTIME_TOOLS BIONIC
bash tools/managed-boot/run-signed-apk.sh --installed-native ENTRY_BASENAME RUNTIME_TOOLS \
    QEMU CROSS LIBLLVM LLD BIONIC SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR \
    DDB_NESTED_APK_READER DDB_MANAGED_FIXTURE EXPECTED_PACKAGE EXPECTED_CERT_SHA256 \
    NEW_OUTPUT_DIR BASE_APK [ASSET_SPLIT_APK ...]
```

This remains a bounded developer launch lane, **not an arbitrary Android
runtime**: no unsupported native descriptors, no code/resource-bearing splits,
multiple launch targets, or unknown Android API emulation. It does not run Among Us and does not implement Unity
native boot, hardware graphics or a persistent interactive session. An
unavailable Android class/method is diagnosed, never fabricated. Native admission never silently falls back to loading a package ELF; unsupported loader/library/descriptor contracts are refused before publication. The headless sandbox is an existing bounded test
isolation mechanism, not a claim that all hostile APKs are safe.

Independent SDK build, launch through this entrypoint, exact asset-derived
frame, wrong cert, missing required split and native-declaration controls:

```sh
bash tools/managed-boot/tests/external-apk/run.sh \
    SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR DDB_NESTED_APK_READER DDB_MANAGED_FIXTURE
```


The external-native acceptance builds the DDB runtime and an independent
developer ARM64 module with three registered scalar methods, signs the
base and assets-only split in a separate build step, then invokes the
same launcher. The actual ARM64 state/argument/result/void side effect
and signed split asset determine the expected exact 32×24 Canvas pixels.

For a developer APK that uses normal Android `System.loadLibrary("name")`
rather than the explicit prebound scalar fixture contract, use the same
arguments with `--installed-native-load` instead of `--installed-native`.
Only exact direct translated method references are relinked to the admitted
loader; the source signed APK, bytecode bodies, and DEX-to-class inventory
remain unchanged. The library name must match the admitted entry basename;
there is no host library search. Registration uses the actual class without
initializing it before Application startup; repeat loads of the admitted
library are idempotent, and a missing/invalid load does not publish a frame.

The external-native acceptance run with `--normal-load` constructs an ordinary
Android Application that loads from onCreate, an Activity that makes an actual
ARM64 JNI call in its static initializer, and a repeated load. Separate signed
manifest controls exercise invalid and missing loads without changing DEX
or native module bytes.

The explicit `--installed-general` profile adds multiple actual declaring
classes, independent static and instance methods and primitive JNI signatures:
zero or one int/long/boolean argument and void/int/long/boolean return. The
signed DEX method inventory includes every owner, name, descriptor and
staticness. The JVM verifies those declarations against actual app classes
without initializing them; ARM64 JNI_OnLoad has to register **all** admitted
methods before Java receives acknowledgment. Unknown descriptors and
incomplete registration are refused. Ordinary Application loadLibrary and
Activity initialization are preserved, even when the launcher Activity owns no
native methods. Actual typed calls use registered pointers and the real
instance receiver class; this is not a generic JNI object/reference runtime.

Native launch profiles can stage a bounded, signed, reachable ARM64 dependency
graph. Use the optional `--ndk-scalar-v1 TRUSTED_NDK_DIR NATIVE_BYTE_BUDGET`
prefix before the native profile to enable the separately built
libandroid (AConfiguration-only) and liblog (bounded stderr) registry.
Build the registry with:

```sh
bash tools/live-jni-bridge/build-installed-ndk.sh RUSTC LLD BIONIC TRUSTED_NDK_DIR
```

The selected signed native graph must resolve every dependency without
unselected modules or runtime-name shadowing. Only registry libraries
explicitly requested by graph admission are copied and their SHA-256
receipts verified. Unknown Android libraries/symbols, absent helper splits or
exceeded native byte budget fail closed. No broader Android or Unity
compatibility claim is made.

Run the existing independently built external-native acceptance with
`--general` for actual non-Activity multi-owner instance JNI long/boolean
semantics and missing registration refusal, or `--ndk` for a separately
signed helper-library split, its real constructor, AConfiguration and
Android log output participating in an exact asset-derived software frame.
