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

The general profile additionally admits exact void method descriptors
`(Ljava/lang/String;)V`, `(ILjava/lang/String;J)V`, `(II)V`, `(JJ)V`,
`(JJZ)V`, and `(Ljava/lang/Object;)V`. Strings are nullable and bounded
to 2048 UTF-16 code units / 6144 modified-UTF-8 bytes; the host obtains
actual HotSpot JNI string data, and the guest exposes scoped JNI string
handles, getters and matching releases. Object arguments are null or an
actual instance of an exact admitted declaring class; aliases and
GetObjectClass are grounded in actual JVM objects. Unsupported/oversized
arguments terminate before frame publication. Arbitrary object methods,
arrays, reference results, other JNI descriptors and classes are not
implemented by this bounded profile.

The independent developer acceptance `external-native/run.sh --payload`
uses actual normal Application library loading and an independently
compiled ARM64 module. Its exact signed DEX declares native string,
multiargument and object methods on a non-Activity owner. Embedded NUL,
UTF-16 surrogate pairs, modified-UTF-8 bytes, both pointer releases,
nullable values, primitive extrema, object identity and signed asset data
must all be accepted before its exact Canvas frame. Separate signed
manifest variants exercise foreign object and oversized String rejection.

## Actual installed native EGL window frame

The explicit `--ndk-surface-v1` registry and
`--installed-general-surface` launch profile together admit
`(Landroid/view/Surface;)I` on a declared native owner. This profile uses
ordinary Android Application loading and the actual managed Surface
object created through SurfaceHolder, not fixture dimensions or a guest
pointer. The trusted JVM reads one live generation/width/height snapshot
before and after the native call. A retired/null/unattached Surface
cannot become a native window. The worker issues a scoped ANativeWindow,
and EGL window-surface calls target a bounded headless real Mesa renderer.
The supervisor compares the actual Mesa readback with the posted native
window bytes and retains one frame only after clean guest/JVM/asset service
completion. This is first-frame developer compatibility, not a full
interactive Unity/Android platform.

```sh
bash tools/live-jni-bridge/build-installed-surface.sh RUSTC LLD BIONIC TRUSTED_SURFACE_DIR
bash tools/managed-boot/run-signed-apk.sh \
    --ndk-surface-v1 TRUSTED_SURFACE_DIR NATIVE_BYTE_BUDGET \
    --installed-general-surface ENTRY_BASENAME RUNTIME_TOOLS QEMU CROSS LIBLLVM LLD BIONIC \
    SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR DDB_NESTED_APK_READER DDB_MANAGED_FIXTURE \
    EXPECTED_PACKAGE EXPECTED_CERT_SHA256 NEW_OUTPUT_DIR BASE_APK [ASSET_SPLITS ...]
```

The new private output includes actual `frame.rgba`, the RGB conversion
`frame.ppm`, and `surface.txt` (generation width height), plus a separately
named `canvas.commands` managed lifecycle receipt and translated class
inventory. The latter is never substituted for the displayed native frame.
The independent `tools/managed-boot/tests/external-surface/run.sh` builds
and signs the developer package separately, renders a 40×30 SurfaceHolder
frame through real native EGL, checks source asset-derived pixels, verifies
native-window token retirement and managed destruction, and rejects signed
null/unattached/retired Surface variants. The existing signed Window
lifecycle suite additionally checks live resize preserves generation, invalid
layout rollback, replacement, and hide/destroy invalidation.

The general JNI profile additionally admits `([B)V`, `([I)V`, `()[B`,
`()[I`, `([B)[B`, and `([I)[I`. The trusted JVM reads actual bounded
byte/int arrays (4096 bytes or 1024 ints), and the guest provides scoped
JNI GetArrayLength, Get/Set*ArrayRegion, New*Array and identity functions.
Verified mutations are written back to the actual input array. A native
return is null, the actual input alias, or a valid newly allocated typed
array represented by a real JVM New*Array result; unsupported references,
types, lengths or regions abort without output. Arbitrary arrays and other
reference returns remain unsupported.

The independently authored `external-native/run.sh --arrays` test
checks signed extrema, real mutation/writeback, native-created zero
initialization and return values, Java reference identity, and nulls before
the asset-derived software frame. Four separately signed negative variants
verify oversized byte/int arrays, out-of-bounds JNI region and wrong local
return reference refusal.

The explicit `--installed-general-assets` profile, paired with
`--ndk-scalar-v1` and signed graph admission of libandroid, adds
`(Landroid/content/res/AssetManager;)I`. The trusted JVM checks the
actual object is the current package's still-open process AssetManager on
the owner thread before and after the native call. A caller-created
same-class manager, null, closed or retired manager is not valid.
The Java and native guests receive separate inherited request/reply pipes
bound to the same exact signed package asset broker. Actual ARM64
AAssetManager_fromJava obtains a scoped capability, supports bounded
AAsset_open/read/seek/length/remaining and directory open/next/rewind/close,
and revokes every manager/file/dir at return. Multiple scoped native calls
reuse the authenticated session but not previous tokens; the final native
broker END must be acknowledged before frame publication.

Run `tools/managed-boot/tests/external-native-assets/run.sh` with the same
pinned SDK, converter, reader, renderer and ARM64 runtime toolchain
arguments. It separately builds a developer APK and asset-only split,
reads/rewinds/ranges/listings through two actual native AssetManager scopes,
intentionally leaves handles for scope teardown, checks stale tokens,
and independently verifies the same bytes through Java AssetManager before
drawing its frame. Signed null/closed controls fail without output.

General JNI also supports exact `()Ljava/lang/String;` and
`(Ljava/lang/String;)Ljava/lang/String;`. Guest NewString/NewStringUTF
constructs bounded UTF-16 or canonical modified UTF-8; host JNI creates an
actual Java String and verifies both representations. Results can be null,
the actual input alias, or a current valid new local string; malformed
modified UTF-8 and wrong/retired local return references are refused.
The independent `external-native/run.sh --strings` acceptance checks
embedded NUL, surrogate pairs, alias and fresh object identity, nullable
returns, and three separately signed invalid-reference/encoding controls.
The distinct `--ndk-audio-v1 TRUSTED_NDK_DIR NATIVE_BYTE_BUDGET` and
`--installed-general-audio` profiles enable actual signed app OpenSL ES
through a dedicated inherited PCM/acknowledgment transport and bounded
asynchronous capture worker. Build the registry with:

```sh
bash tools/live-jni-bridge/build-installed-audio.sh RUSTC LLD BIONIC TRUSTED_NDK_DIR
```

The signed graph must request libOpenSLES.so; no audio device or
audio playback is opened. A successful run publishes actual `audio.wav`
(stereo PCM16 48k, up to 512 packets) with the managed Canvas receipt.
The app must create/use/retire actual supported OpenSL queue/player/mix/engine
objects, the capture worker must finish and ACK, and the guest/session must
complete cleanly. Unsupported format, missing runtime dependency, absent
PCM, or live audio objects refuse publication. The independent
`tools/managed-boot/tests/external-audio/run.sh` builds and signs an app
that queues six arithmetic-test 480-frame packets with genuine asynchronous
worker callbacks, exact count/index/60ms position, actual object teardown
and a sample-by-sample PCM oracle, followed by signed no-audio/leak and
missing-registry controls.

An explicit `--installed-general-threads` profile adds bounded actual
JavaVM GetEnv/AttachCurrentThread/DetachCurrentThread for app-created
native pthreads during admitted primitive JNI calls. Each worker is backed
by a real attached HotSpot native worker lease, distinct from owner JNIEnv;
actual worker GetVersion/GetJavaVM and repeated attach/GetEnv identity are
checked. Detach must complete before returning from the native call.
A leaked attached thread or owner JNIEnv use by a different thread aborts
without publishing any output. Broader JNI operations from worker threads
remain unsupported.

The independent signed `external-native/run.sh --threads` acceptance
creates and joins two real Bionic pthreads, checks their detached state,
actual worker attachment and real JVM version/VM identity, repeat attach,
detach and restored owner environment, followed by the signed asset-derived
software frame. Separate signed manifest controls exercise leaking an
attachment and wrong-thread use of the owner JNIEnv.
The bounded Surface profile now preserves 1–3 actual EGL presentations
within one live managed Surface scope and at most eight across the process.
Every frame carries authenticated generation and dimensions; actual Mesa
readback must still byte-match posted native window storage. Private
`frames.txt` lists sequential frame index, generation, width, and height.
Each indexed `frame-N.rgba` and actual RGB conversion `frame-N.ppm` is
published only after successful whole-session close, with the last indexed
frame also under `frame.rgba`, `frame.ppm` and `surface.txt`. All
previous output limits and native Surface identity/retirement checks apply.

For explicit lifecycle acceptance only, `--installed-general-surface-interaction`
uses the existing bounded interaction driver rather than the normal cold
one-frame Activity path. Default direct launch does not inject touch
events. The independently authored signed
`external-surface/run.sh --multi-frame` verifies two swaps in one original
32×24 EGL context, actual 40×30 same-generation SurfaceHolder resize, and
actual 24×16 replacement with a new generation. It checks all four indexed
pixel/dimension receipts, last aliases, stale EGLSurface/context rejection, native-window retirement, both
managed Surface retirements, and signed stale-after-present/no-publication,
null and unattached controls.

### Combined installed native services

The explicit combined profile keeps the exact signed package and dependency
admission, with both admitted AssetManager and Surface JNI declarations. Build
the registry with `build-installed-surface.sh RUSTC LLD BIONIC_ROOT NEW_OUT_DIR --combined`.
Launch using `--ndk-combined-v1 REGISTRY NATIVE_BYTE_BUDGET` and
`--installed-general-combined ENTRY_BASENAME RUNTIME_TOOLS QEMU CROSS LIBLLVM LLD BIONIC`.
The registry includes actual libandroid/AAsset, EGL/GLES and OpenSL. The native
peer receives three distinct owned pipe pairs: AAsset request/reply 3/4,
audio 5/6 and EGL 7/8; JNI alone uses stdin/stdout. Only the trusted
supervisor creates these endpoints; no app-selected FD/path or network access.
The exact managed Surface receipt bounds each native drawing scope while
the independent audio capture thread handles bounded asynchronous packets.
Both reference scopes retire independently, audio must end cleanly with
worker teardown, and the native frame and WAV are atomically published only
after managed, native, audio and signed asset broker completion. Failure
publishes neither. Existing scalar, asset, graphics and audio modes are unchanged.

Run `tools/managed-boot/tests/external-combined/run.sh` with the same eleven
pinned tool arguments as the external-surface test. It independently signs
one authored Activity calling native AAsset twice, drawing an asset-derived
40×30 frame through EGL/GLES and capturing six 480-frame PCM packets via a
distinct Bionic pthread; the fixture verifies every pixel and PCM sample.
Null AssetManager, null Surface, leaked audio, wrong mode and existing output
are refused without publishing. This is a bounded developer-app integration,
not arbitrary JNI concurrency, persistent engine windows, multiple audio
players, unrestricted native imports, or game launch.

### Opt-in larger managed class inventory

Managed-only developer APKs with more than 20,000 DEX classes can explicitly
request `--managed-class-budget=N` as a leading option to
`run-signed-apk.sh`, where 20,001 ≤ N ≤ 50,000. The same cap is enforced both
per DEX and across all selected DEX class definitions, with a shared
2,000,000 encoded field/method parse-work cap, duplicate and
reserved class rejection and exact translated JAR inventory matching.
The opt-in Python APK and JAR preflight each runs with 512 MiB address space,
20 CPU seconds, 30 wall seconds and 128 MiB single output limit. Only the
trusted converter receives a bounded expanded resources profile:
512 MiB heap, 2 GiB address-space cap, 90 CPU seconds, 120 wall seconds,
128 MiB single output file cap. The actual app JVM keeps its original
limits; APK raw and expanded entry caps, signature checks, native admission
and asset broker bounds are unchanged. Native launch modes explicitly reject
this option. Large raw pack admission is a separate problem from DEX count.

The independently signed `tests/external-large/run.sh` witness generates
30,052 classes across two DEX files, loads a class from the second DEX through
the actual translated app classloader and renders signed split asset color.
The default 20,000 aggregate cap, insufficient explicit cap, hard-max
overflow, incompatible native mode and wrong signer all refuse publication.
A small intentionally malformed synthetic DEX with repeatedly aliased class
data verifies the aggregate parse-work rejection. The fixture is developer
owned and does not contain any third-party app code or data.
### Explicit large asset-only split budget

The optional leading `--asset-split-budget=BYTES` permits a larger set of
**asset-only** non-base members, not a larger executable or DEX budget.
The integer must be greater than 128 MiB and at most 1792 MiB. The selected
raw APK set stays below the 1792 MiB classic-archive bound; both the total
raw asset-member bytes and total declared expanded asset-member bytes must
fit the explicit budget. Each individual asset remains limited to 128 MiB.
Existing native/base size, expanded, graph and module byte limits are unchanged.

A private disk-backed stage is made beside the new output directory (not
the potentially RAM-backed default temporary directory). It checks enough
free space for the two exact raw copies, scratch allowance and 2 GiB reserve.
The private wrapper stores already-compressed APKs without an outer
Deflate pass. Each original selected member is v2/v3 verified and must match
the expected certificate. The trusted native stager and asset broker also
verify and classify the same immutable exact signed view: manifest,
optional pinned empty resources table and bounded assets only. A positive
strict asset-only role has no DEX, native libraries or split resources; the
package, version and split identity still have to agree before admission.
No large raw file is copied into the native staging path; no asset content
is expanded to disk. The existing broker still has bounded chunk, handle,
replay, aggregate work and catalog limits. This is not support for arbitrary
large code-bearing APKs or arbitrary resource tables.

The independently signed `tests/external-large-assets/run.sh` exercises two
70 MiB generated assets, exact streaming-byte checks, actual ARM64 native
calls and an exact managed frame, plus default budget, undersized budget,
wrong signer, large base, malformed path and mixed-code refusals. The
original test APKs are not changed.


### Opt-in larger native scalar app class inventory

A separately built developer-owned APK can explicitly select
`--native-class-budget=N --installed-general` (20,001–50,000 classes),
with no NDK registry or additional installed services. This option only
raises the bounded DEX/JAR class inventory and conversion/relink work limits;
it retains the managed preflight CPU/address/file limits, unchanged native
module and method admission, verified signer, exact local class inventory,
native declaration registration and JNI call bounds. The existing
`--managed-class-budget` remains managed-only. The actual application
JVM still runs with the original resource caps.

The signed `tests/external-large-native/run.sh` fixture has 30,053
developer-authored classes in two DEX files. Its Activity loads the final
class using its own translated classloader; an admitted ARM64 module
processes signed split asset color and draws the expected frame. Default,
too-small, excess, wrong profile, wrong signer and unsupported native
descriptor controls refuse publication. This is not a general native-game
or expanded native dependency admission profile.

The class and asset budgets may both be explicitly selected before other
launch arguments, in either order. Each option is accepted at most once;
neither implicitly raises the other. The native large-class fixture checks
both orders against the same signed package and rejects duplicate options.

### Persistent installed Surface context (explicit profile)

The existing strict `--installed-general-surface` profile still requires
a real present and complete EGL/window retirement within each admitted
Surface call. The separate `--installed-general-surface-persistent` mode
uses the same pinned Surface NDK registry and exact typed
`(Landroid/view/Surface;)I` JNI arguments. It admits one actual initialized
Mesa EGL context/window across multiple separately validated callbacks:
an application may bind without presenting, render later, and explicitly
terminate EGL and release its app-owned window before real managed resize
or destruction. The retained native owner is pinned to its pthread; the
window, EGL and GLES capabilities are inactive outside a checked Surface
callback, and call-local JNI references expire on each return.

The current generation and dimensions must stay identical during a retained
lease. Resize or replacement requires retirement first and a new context
with fresh opaque native handles. The host retains the real renderer child
until actual EGL termination and checks every ANativeWindow post against
Mesa's exact pixels. No output is published until at least one verified
present and a fully retired, successful Android and ARM64 session.
Three presents per context, eight total frames, one retained window/context
and the existing bounded headless process durations apply. This is not
unbounded rendering, arbitrary cross-thread graphics, persistent context
across resize, or an Android desktop window.

The explicit `--installed-general-surface-persistent-interaction` variant
uses the existing application-driven managed input acceptance fixture.
Normal persistent mode does not inject those input events.

### Combined persistent native services

The explicit `--installed-general-combined-persistent` mode uses the
same pinned `--ndk-combined-v1` registry as the strict combined profile
but retains a real EGL context across validated Surface calls. Native
asset scopes are still short-lived, tied to the actual current package
AssetManager and the JNI owner pthread; a copied JNIEnv/reference from
another pthread does not admit a manager. Existing scoped C handles and
IPC limits are unchanged. Native OpenSL workers continue to deliver real
bounded PCM concurrently. The channels remain independent: native assets
use FDs 3/4, audio uses 5/6, and EGL including the trusted scoped call
boundary uses 7/8. JNI control never consumes those binary records.

Persistent graphics state is suspended outside actual Surface callbacks.
The exact current managed generation/geometry must be revalidated on every
render or retire call, and a context must be explicitly retired before
resize/replacement; native asset handles must be revoked and audio workers
joined before final END receipts. Only a clean entire session may publish
the exact real frames and audio together through the existing atomic
no-clobber publisher. The three-frame-per-context, eight-frame-per-session
and PCM/asset bounds are unchanged. No device playback or desktop window
is implied. The optional `--installed-general-combined-persistent-interaction`
variant explicitly exercises the authored managed interaction driver; it is
never enabled automatically.

### Combined persistent services and owner-instance Java callbacks

Use the explicit `--installed-general-combined-persistent-callbacks-interaction`
interaction-only launch flag with the existing `--ndk-combined-v1` registry to combine the
persistent Surface lifecycle, native AssetManager access and asynchronous
PCM capture with bounded app-owned Java callbacks. Callback calls use
primitive native declarations and the actual owner receiver; graphics and
asset arguments are still handled only by their separate service calls.
This does not permit arbitrary JVM object arguments or worker callbacks.

The signed developer-owned witness is
`tools/managed-boot/tests/external-combined-persistent-callbacks/run.sh`
with the same eleven pinned tool arguments as the persistent service
fixture. It checks callback results on two independent receivers across
all four rendered frames, signed integer extrema, the original graphics
and audio oracles, ten callback refusals, the nine service refusals and
mode/output controls. No joint output is published after a refused call.

### Exact app-owned JNI reference inputs

The explicit general profile supports one to three application-defined
reference parameters with a void or boolean result, for example
`(Ldev/example/Token;Ldev/example/Selection;)Z`. The complete descriptor is
bounded to 245 bytes. Every declared parameter class must appear in the
admitted signed DEX set and resolve in the same managed application loader.
Argument-only classes do not need native declarations of their own. Exact
descriptor matching preserves overloads; a non-null actual argument must be
of precisely that class, not a subclass, framework class, or foreign-loader
class. Null is supported.

Guest references are opaque, owner-thread, call-local tokens corresponding to
the actual JVM arguments and their exact class/identity; no object fields or
host pointer values cross the channel. For two or three references, the host
checks each non-null argument with actual JVM class and identity operations.
The wire carries only canonical call-local identity indices (null, receiver,
or earliest matching argument). Each argument has its own local handle even
when two arguments alias. Each object argument permits four fresh local class
handles per call; deleting one never permits its token to be reissued. The peers independently enforce the arity, indices,
class consistency and owner thread. Retention to another call, arbitrary
reflection, object construction, object returns and general JNI field access
are not implemented by this profile. The larger scalar class-budget profile
does not admit these references. Two- and three-reference forms may have
one ordinary java.lang.String in any argument position, with at least one
application-defined class parameter. Actual String content is bounded to
2048 UTF-16 units (6144 modified UTF-8 bytes); the host copies both JVM
representations, the supervisor checks canonical payloads and the guest
enforces scoped local references and matching release obligations.
Other platform types, multiple Strings in these new forms, arrays and scalar
mixes are not admitted; the existing explicit descriptors remain unchanged.

The developer-owned fixture builds and signs an APK and asset split, exercises
actual static/instance reference calls and checks the exact resulting Canvas
pixels. It also rejects subclass input, stale call tokens, a deleted same-call
class token, a foreign Java thread, and noncanonical native booleans in
single- and multi-reference calls without publishing any output:

```sh
bash tools/managed-boot/tests/external-app-ref/run.sh \
    SDK_BUILD_TOOLS ANDROID_JAR DEX2JVM_JAR DDB_NESTED_APK_READER DDB_MANAGED_FIXTURE \
    QEMU CROSS LIBLLVM LLD RUSTC BIONIC
```

### Bundled legacy support classes

Managed APKs may include class definitions under the legacy
`android/support/` namespace. DEX inventory and duplicate checks still
apply, and the ordinary parent-first application loader refuses any
bundled support class that conflicts with a parent definition before
activity execution. Platform, JDK and DroidBridge namespaces otherwise
remain reserved. This is managed class admission only: it does not
expand native JNI descriptor or reference admission.

The signed fixture in `tests/external-support/run.sh` verifies an
application-owned nested support class and rendered output, rejects
duplicate definitions and an attempted framework namespace definition,
and checks refusal against a parent-owned support class.

### Disabled application tracing

The public Android `android.os.Trace` API is available in the managed
runtime with tracing disabled because no tracing backend is configured.
`isEnabled()` returns false; synchronous and asynchronous section and
counter calls are side-effect-free. This matches the disabled path of
[Android 15 Trace](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/os/Trace.java):
name validation and event recording only occur while tracing is enabled.
No section names, events, counters or host trace data are stored or
published. Enabled tracing and hidden/system tracing APIs remain unsupported.
The signed `tests/external-trace/run.sh` fixture checks the disabled API
during managed Activity startup, drawing, teardown and worker activity,
including repeated launches.

### Application lifecycle listeners and Bundle string fallback

The managed Application now registers and unregisters real lifecycle listeners
with synchronized ordered snapshots. Duplicate registrations remain distinct;
unregister removes one matching entry; changes during dispatch apply to later
events. Null callbacks are rejected eagerly. The onActivityCreated/Started/
Resumed/Paused/Stopped/Destroyed events run on the attached Activity's main
Looper at its corresponding superclass call, and pre/post notifications
bracket actual driver stages (including the existing interaction pause/resume).
An exception refuses the launch instead of publishing a partial frame.
Cold launch supplies null saved state; this runtime does not yet save/restore
or recreate activities, so it does not synthesize saved-state notifications.

`Bundle.getString(key, fallback)` returns the actual string, including an empty
string, or the fallback for absent, null or differently typed values.

The signed developer fixture at `tests/external-lifecycle/run.sh` verifies
order, re-registration during snapshot dispatch, duplicate events, worker-thread
registration/main-thread callbacks, string fallback and early/late callback
failure with no published frame, using the same five pinned tools as the
managed external APK test.

API semantics: [ActivityLifecycleCallbacks](https://developer.android.com/reference/android/app/Application.ActivityLifecycleCallbacks),
[Application registration and dispatch](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/app/Application.java),
[Bundle string defaults](https://developer.android.com/reference/android/os/BaseBundle).

### Non-visual platform fragments

The cold-launch Activity profile supplies a bounded `android.app.Fragment` manager
with main-Looper `commit`, `commitNow`, `executePendingTransactions`, ordered add/remove,
lookup by tag, and actual host lifecycle callbacks. The driver drains pending actions
at its synchronous lifecycle boundaries; each fragment receives a null (cold) saved
state and its own arguments. Both Context and legacy Activity attach callbacks are
supported. No XML inflation, view containers, transitions, nested managers, retained
instances, back stack, saved-state restoration or state-loss commits are implemented.
Visual views and nonzero container IDs are explicitly unsupported. Callback exceptions
abort publication, including teardown errors. Contract references: Android SDK
[FragmentManager](https://developer.android.com/reference/android/app/FragmentManager)
and [FragmentTransaction](https://developer.android.com/reference/android/app/FragmentTransaction).
The signed `tests/external-fragment/run.sh` fixture exercises this profile through the
normal launcher; its frame is the Activity's own content, not a fragment UI claim.

### Read-only exact application object-array inputs

The explicit general JNI profile accepts one-dimensional arrays of exact
admitted application classes, with void or boolean returns (up to 16
elements). The host checks the real JVM array class and every non-null
element against the admitted declaring-loader class mirrors, then snapshots
only call-local identities, including null, receiver and repeated-element
aliases. Object contents are not transmitted. GetArrayLength,
GetObjectArrayElement, GetObjectClass, IsSameObject and DeleteLocalRef
operate within that snapshot; element and derived class handles consume a
bounded pool of 32 never-reissued locals per call. The snapshot is read-only:
concurrent JVM mutation is not tracked, and NewObjectArray, SetObjectArrayElement,
array returns, nested arrays, platform component types and object field access
are not implemented in this lane. No native access to host JVM addresses.

Activity-instance lifecycle registrations (API 29+) are scoped to that instance,
including constructor registration. Callbacks receive only real driver events on the
main Looper. Each scope snapshots its callback list before dispatch, supports duplicate
registrations and one-at-a-time removal, and synchronizes registration/removal even
from worker threads. The Activity list nests within the Application list: upward
pre/core dispatch is application-first, upward post dispatch is local-first;
downward pre dispatch is application-first and downward core/post is local-first,
with the local list reversed during downward dispatch. The Application order is
unchanged. The cold-launch profile still does not save or restore Activity state.
The separate signed `tests/external-activity-callbacks/run.sh` fixture tests these
ordinary lifecycle behaviors and early/late exception refusal through the launcher.
See [Android Activity API](https://developer.android.com/reference/android/app/Activity#registerActivityLifecycleCallbacks(android.app.Application.ActivityLifecycleCallbacks))
and [AOSP Activity dispatch](https://android.googlesource.com/platform/frameworks/base/+/master/core/java/android/app/Activity.java).

### Looper-owned software frame callbacks

`android.view.Choreographer.getInstance()` is local to a prepared Looper. A
callback can be posted or removed from another thread, but dispatch belongs to
that Looper. The supported `FrameCallback` APIs use a 16.666667 ms nominal
software timer, monotonic `System.nanoTime()`-based timestamps, one-shot posts,
ordered equal-deadline messages, next-tick reposts and identity-based removal
of queued callbacks. Pending callbacks share the existing bounded Handler
queue and are discarded by normal Looper teardown. Delays above one day or
posts to closed/full queues are explicitly refused. Timer deadlines are not
hardware vsync. Late callbacks may observe an older nominal timestamp than wall
clock dispatch; an out-of-order enqueue is clamped to the last delivered tick
so each owner's callback timestamps never move backwards.
This profile does not provide VsyncCallback, display refresh selection, frame
metrics, animation/traversal phases, or GPU presentation. The normal launcher
still draws one synchronous Activity frame and ends; future main-Looper frame
callbacks are not a recurring Activity render loop. Worker Loopers execute
actual callbacks while alive. API reference: [Choreographer](https://developer.android.com/reference/android/view/Choreographer).

### Fixed-window Activity orientation and attributes

The admitted launcher manifest's numeric `screenOrientation` (public values -1–14)
is reflected in ActivityInfo snapshots and initial Activity requested orientation.
`setRequestedOrientation` changes only that logical request; it does not rotate,
resize, re-create the Activity, or fake a configuration callback. Display metrics and
rotation describe the actual fixed software fixture. Window LayoutParams expose a
bounded mutable value subset and platform changed-mask copy semantics; Window keeps
its own attribute object and applies a validated copy on its main Looper. Direct
mutations to its returned attribute object are not applied until an explicit setter.
Only the fixed, opaque, match-parent application window and `FLAG_NOT_TOUCHABLE`
(which gates real Activity input dispatch) are supported. Other enabled flags,
including fullscreen, display power, or secure-window requests, non-default geometry,
window orientation and formats explicitly refuse application. No device policy,
physical rotation or refresh changes are implied. `FEATURE_NO_TITLE` requests are
supported before content installation for the existing title-free software window;
unsupported features return false, and late requests throw. Applied attribute
changes invoke the Activity's own `onWindowAttributesChanged` callback.
The signed `tests/external-window-orientation/run.sh` exercises manifest default and
explicit requests, state/copy/mask behavior, exact Activity frame and refusal controls.
`tests/run-window-input-contract.sh` exercises the real driver input gate and
rejects a malformed orientation report. Platform references: [Activity](https://developer.android.com/reference/android/app/Activity#getRequestedOrientation()),
[Window](https://developer.android.com/reference/android/view/Window), and [WindowManager.LayoutParams](https://developer.android.com/reference/android/view/WindowManager.LayoutParams).

### Local Intent values and URI syntax

The supported in-process `Intent` stores data URI, MIME type and typed scalar
extras (String and the eight Java primitive types). `setData`/`setType` clear
the corresponding type/data field, while `setDataAndType` preserves both.
Extras are copied on access and replacement, preserve null String membership,
and return exact-type values or caller defaults. URI parsing supports strict
`java.net.URI` syntax up to 8192 characters, raw source identity, encoded and
decoded components; Android's more permissive parsing, builders, Parcelable,
URI grants, content access, external component lookup, dispatch and network
access are not implemented. Existing raw WebView error-request URI objects
retain their original text but do not supply parsed components. See
[Intent](https://developer.android.com/reference/android/content/Intent)
and [Uri](https://developer.android.com/reference/android/net/Uri).
The signed `tests/external-intent-resources/run.sh` fixture exercises these
local APIs and actual default scalar ARGB resources through Canvas, never an
external intent launch.

### Local bound services (no Binder IPC)

An explicitly named, enabled, non-exported, unprivileged, same-process service
from the verified manifest can be bound by the active Application or Activity
with `BIND_AUTO_CREATE`. Unsupported declarations (remote, exported, isolated,
permissioned, filtered, foreground, etc.) are not admitted. Missing/external
components return false; implicit requests and unsupported flags refuse binding.
Service/connection callbacks run on the actual main Looper; Application startup
queue drains before Activity entry and the bounded synchronous Activity driver
also drains service work after launch and after interactive input. A service is
created once per live explicit filter and its actual app-authored `Binder` is
returned to connected clients, or `onNullBinding` when `onBind` returns null.
A copied Intent prevents later mutation from altering the bind/unbind arguments.
Owner+connection identity tracks registrations; duplicates and alternate live
filters refuse, pending canceled binds do not callback. Last client retirement
calls real `onUnbind` and `onDestroy`; Activity clients retire at Activity exit
and remaining Application clients before output publication. Normal unbind does
not synthesize a disconnection. Uncaught callback/teardown failures deny output.
No started/foreground service, persistent service or rebind, service-as-client,
implicit dispatch, system services, remote Binder, Parcel, IPC, networking or
external/package permission effects are implemented. Locally retained Java
Binder references are ordinary Java objects, not revocable remote capabilities.
See [Bound services](https://developer.android.com/develop/background-work/services/bound-services)
and [ServiceConnection](https://developer.android.com/reference/android/content/ServiceConnection).
The signed `tests/external-local-services/run.sh` fixture tests actual lifecycle,
identity, null binding, owner isolation, cancellation and failures.

### Truthful software display capability and local logging

The managed package manager reports only the supported unversioned landscape
software screen feature. The signed launcher's Canvas is 32×24, density 160,
and the explicit interaction fixture resizes to 40×30. This does not assert
physical display or touch hardware, sensor, radio, camera, microphone, GPU,
or Android device identity; unknown, unsupported and higher-version features
return false. Manifest minSdk/targetSdk remain app declarations, not platform
identity. `Build.VERSION.SDK_INT`, device model, serial, attestation and ABI
identity are not fabricated by this managed JVM profile. See Android
[PackageManager](https://developer.android.com/reference/android/content/pm/PackageManager).

`android.util.Log` supports local caller-supplied message text and severity
(Info through Assert; Debug/Verbose filtered), including println, Throwable
overloads with details deliberately omitted, and isLoggable. Each process
allows 128 emitted records, tag up to 64 and message up to 1024 UTF-16 code
units; filtered or over-budget input returns zero. Control/format characters,
line breaks, backslashes and surrogate code units are escaped into a single
record. Positive return indicates emitted record size. Unknown priority and
null message are refused. `wtf` emits Assert, not a platform fatal policy.
The sink is the existing local stderr diagnostic stream, without logcat,
Android system property configuration, implicit exception/host metadata,
credential lookup, or external transport. Apps should not log credentials;
this is not an arbitrary message-content secret classifier. See Android
[Log](https://developer.android.com/reference/android/util/Log).

### App-private dynamic broadcasts

Active Application and Activity instances may register app-authored,
`RECEIVER_NOT_EXPORTED` receivers on the main Looper with action-only filters
and send ordinary asynchronous intents explicitly targeted to the same package
(`setPackage(getPackageName())`). Actions must be namespaced to the app, not
system namespaces. No legacy unflagged/exported registration, sticky queries,
ordered/system/protected broadcasts, URI/MIME/category/component/flagged intents,
permissioned broadcasts, custom schedulers, manifest receiver dispatch or external
package delivery is supported. Filters and intents are copied before admission;
matching registrations are snapshotted at send and each receiver obtains a fresh
Intent copy. Unregistration and retirement cancel pending callbacks, including
re-registration of the same receiver object. Registrations and the pending queue
are bounded to 32 each, with at most 128 scalar extras, 256-character keys,
4096-character string values and 65536 aggregate extra characters. A single
drain handles at most 128 queued broadcasts (including self-replenishing posts);
exceeding the bound fails rather than starving lifecycle work. The bounded
Activity driver drains after startup and input;
remaining Application callbacks can run on its real main queue after Activity
retirement and before frame publication. The registry is closed at process exit;
uncaught receiver failures abort publication, including late failures. Normal
non-sticky registration returns null, not a synthesized sticky Intent. See
[Broadcasts overview](https://developer.android.com/develop/background-work/background-tasks/broadcasts)
and [Context](https://developer.android.com/reference/android/content/Context).
The signed `tests/external-local-broadcast/run.sh` fixture exercises actual owner-
scoped delivery, mutable value isolation, unregister/re-register and teardown.
