# Authored Activity JNI bridge

The signed managed-boot runner uses this module after package admission and the
Activity's normal startup sequence. `NativeBootstrap.bind()` receives the actual class
from HotSpot after startup and initiates the supervisor handshake. AArch64
`JNI_OnLoad` uses the typed JavaVM/GetEnv and JNIEnv/RegisterNatives ABI. The
guest method is selected by the validated registration declaration set, not by
an exported static method name. The host checks the static method descriptor
and registers its same-signature trampoline with HotSpot. A failed handshake
rejects the session and no frame is published.

The authored frame/event call passes a real Java String into the trampoline. The guest
asks the JVM to resolve the object's class, look up `String.length()I`, and call
it. HotSpot computes the actual UTF-16 length (including the fixture's surrogate
pair). Its Class and method references stay in HotSpot; no cross-process JVM
pointer is exposed. The guest has only same-thread, active-call local witness
tokens. This module does not yet implement general reference lifetimes,
arbitrary RegisterNatives records/signatures, JNI thread attach, Java
exceptions forwarded to the guest, or a real Android application's JNI surface.

Use [the existing signed package runner](../../tools/integrated-boot/README.md) for
the complete SDK, DEX, signature, Bionic, GLES and audio validation. Any
source-to-HotSpot check built with javac and local authored manifest reports
exercises the identical Activity and native protocol but cannot count as a
signed-APK or DEX regression run.

## Scoped reflection callbacks

The installed general bridge accepts the exact Android JNI descriptor
`(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;`
and four-argument primitive calls `(IIII)V` and `(JJJJ)V`. The long key stays
an opaque signed value. HotSpot retains the Class, Method and Object[] and
resolves identity checks, array element reads and object classes inside the
calling native frame. The guest can look up and call the supplied Method's
`getDeclaringClass`, `getReturnType` and `getName` with `CallObjectMethodA`.
Each returns a live local reference that the guest can return to Java.

Every call allows 16 array arguments, 11 additional non-null local references
and 64 protocol commands including the return. Slots expire on deletion and
are never reused within the call. Unsupported lookups, out-of-range reads
and stale results fail the session. Arbitrary reflective invocation, array
writes, exception propagation, global references and cross-call retention
remain unsupported. The signed `external-native/run.sh --multi-string` test
checks identity against the original Java references and verifies the
metadata returned by actual ARM64 JNI calls.

## Admitted declaration identity

The authored runner now derives the package, launcher and one ARM64 native
member from the verified APK reports. It stages that exact signed module at
a fixed isolated runtime path. After the admitted Activity is instantiated
and attached, the trusted Launcher reflects all declared native methods.
The bounded profile supports one static method of each descriptor:
`()I`, `(I)I`, `()V`, and the existing frame entry `(ILjava/lang/String;)I`.
The frame entry remains required by this authored runner. Unknown signatures,
instance methods, duplicate signatures and overloaded names are refused.
Both host and guest validate the complete declaration set; the signed native
library's actual `JNI_OnLoad` must register precisely the admitted set.
Each descriptor uses its own correctly typed trampoline and guest function
pointer. The scalar path transfers signed i32 values with bounded line
messages and returns the guest's actual result; void invocation acknowledges
only completed guest execution and aborts the isolated JVM on a transport
fault. It does not fake a successful method return. JNI registration
no longer depends on an app-defined `Java_..._bindBridge` export.

Run the existing signed authored package command with
`DDB_AUTHORED_FIXTURE_VARIANT=alternative` to exercise the separate
`dev.ddb.alternate.AlternateActivity`, native `advanceNative`, and
`libalternate_entry.so`. The `classic` default uses the original names.
`DDB_AUTHORED_FIXTURE_FAULT=guest-class`, `guest-method`, or
`unsupported-descriptor` are authored signed-runtime refusal controls; use
the Bionic raster mode for these failure tests and require no committed output.

This is not general Android `System.loadLibrary` or JNI: arbitrary native
descriptors, repeated registration calls, native calls in class initializers,
and general native dependency graph handling remain unsupported. App-defined drawing/event
contracts and the fixed bounded String dispatch are still fixture-specific.


The signed Java Activity tests all four descriptors, including a negative
integer, repeated reads of guest-owned state, and the side effect of the void
call. The native authored frame/event witness checks that a local String
token from a previous call cannot resolve in the next and that a deleted
Class token cannot be used for lookup. These are scoped guest tokens only;
the real host class reference is deleted in the current JNI native call.
Scalar calls carry no object references; this is not global refs, thread
attachment, arbitrary callbacks or JNI exception propagation. The runner
still uses its fixed authored lifecycle/graphics event contract.

Additional freshly signed Bionic raster refusal controls:
`DDB_AUTHORED_FIXTURE_FAULT=wrong-secondary` (only secondary name differs),
`missing-declaration` (subset of methods), and `duplicate-descriptor`
(ambiguous declaration). They must refuse before publishing a frame.

## Direct installed native scalar mode

The runtime-only builder `build-installed-native.sh` compiles the trusted
host bridge, supervisor and ARM64/Bionic harness with pinned tools. It does
not build or modify any app module. The independently signed developer
APK's admitted native library is staged separately by the launcher's
identity/ELF graph verifier, not by this script.

The direct mode accepts a nonempty set of distinct static scalar native
declarations on the admitted launcher Activity: `()I`, `(I)I`, `()V`.
It has no required frame-entry method and does not impose the authored
fixture lifecycle tickets or native return values. Bounds are one method
per supported descriptor, one registration batch, and at most 128 native
calls; at least one real call must complete. The actual guest JNI_OnLoad
must finish successfully before registration is acknowledged. The native
module is mapped in the existing isolated ARM64/Bionic process, which
exits before the supervisor allows the trusted JVM to return its bounded
managed Canvas commands. An invalid declaration, failed registration,
guest load/invocation failure, unexpected protocol data, or unclean
termination refuses output.

Installed scalar mode exposes no native asset pipe, Java object pointers,
arbitrary JNI method lookup, thread attachment, native presentation,
System.loadLibrary/class-initializer support, or general Android service
compatibility. Guest GetVersion reports the version negotiated by this
bounded guest interface. The active host/guest scalar transport is
synchronous; it does not pretend unimplemented JNI operations work.
A signed developer module must explicitly fit the stated ABI contract.

### Normal Java native load for an admitted developer package

In the opt-in installed scalar launch path, the original signed APK can
use ordinary `System.loadLibrary("name")`. The trusted link step
`relink-native-load.py` runs after the pinned DEX translator and exact
class-inventory check. It changes only constant-pool Methodref owners of
that exact signature in a new translated JAR; the original APK, DEX and
translator are untouched. Existing class indices and bytecode and other
System methods are unchanged. Method-handle references and alternative
native load APIs are explicitly refused.

The trusted InstalledLauncher configures NativeLoad with the admitted
app classloader, manifest Activity and exact signed native basename before
starting Application or Activity initialization. A load must come from
the same app classloader on the admitted thread. An unadmitted name fails
rather than searching the host. The admitted Activity Class is resolved
without initialization and its declared static scalar methods are
validated. The actual HotSpot RegisterNatives binds that Class directly
(no GetStaticMethodID that could force its initialization) only after
the isolated ARM64 worker receives the matching JNI declaration batch.
The first successful load returns after JNI_OnLoad completion; repeated
loads of the same entry are idempotent. Recursive/failed loads are
rejected. The direct mode still enforces all scalar launch bounds and
does not implement arbitrary Android classloaders, native signatures,
global references, native Java callbacks or loading multiple entries.

### Multi-class primitive installed declaration plan

The `--installed-general` supervisor mode extends the normal library-load
path to multiple native-declaring classes owned by the same admitted
classloader. The trusted signed DEX preflight supplies a canonical inventory
(owner, name, descriptor, static/instance); the Java bridge resolves each
class without initialization and verifies all reflected declarations exactly
match the inventory. Up to 32 classes and 128 methods are accepted. Each
method has its own typed trampoline ID, so matching descriptors in different
classes or overloaded names do not conflate registered entrypoints. The
bounded descriptor set has zero or one int, long, or boolean argument and a
void, int, long or boolean return.

The isolated real ARM64 JNI_OnLoad can find admitted owner classes and
register multiple batches across them. Unknown classes, unsupported
signatures, duplicate or incomplete registrations fail the whole load.
Only after the guest has successfully registered the complete plan does
HotSpot RegisterNatives bind each actual class, retained as a checked global
reference and revoked when the live session finishes. Static call receivers
must match that actual jclass; each instance call must have a live object of
the exact declaring class (subclasses are not yet supported). Instance
GetObjectClass is a call-scoped guest token grounded in the actual host
receiver class, not a JVM pointer; it expires when the call returns.
The protocol supports at most 256 native calls, checks primitive ranges
and boolean values, and transfers the real ARM64 result. No native asset
or graphics success is faked by this scalar profile.

The supported guest JNI slots are intentionally limited: GetEnv,
GetVersion, startup-only FindClass and RegisterNatives, scoped local
reference deletion, and current instance GetObjectClass. Arbitrary
objects, arrays, strings, global references from the app, dynamic method
lookup, thread attachment and other callback signatures are unsupported.
A signed app requiring them is outside this explicit bounded profile.

### Multi-argument and scoped reference arguments

The installed multi-class profile also accepts `(II)V`, `(JJ)V`,
`(JJZ)V`, `(Ljava/lang/String;)V`, `(ILjava/lang/String;J)V` and
`(Ljava/lang/Object;)V`. These signatures retain correctly typed
trampolines on both architectures; int/long and boolean values are
validated before dispatch. Reference arguments may be null. A nonnull
String is captured from the actual JVM using checked GetStringLength,
GetStringChars, GetStringUTFLength and GetStringUTFChars; JVM borrows
are released during that native call. It is privately transported only
inside the isolated session (no contents logged), limited to 2048 UTF-16
units and 6144 modified UTF-8 bytes, and both encodings are validated
before the real ARM64 call. Guest GetStringChars/GetStringUTFChars
provide bounded copies with isCopy=true and require matching release.
The scoped argument token, local Class token and borrowed copies do not
survive a method return. Unknown, stale or mismatched tokens and missing
releases fail the session without publishing a frame.

Three further void signatures are admitted: `(JJJLjava/lang/String;)V`,
`(JJLjava/lang/String;)V`, and
`(ILjava/lang/String;Ljava/lang/String;J)V`. Long values stay signed
64-bit values, and the int stays a checked signed 32-bit value. The
two-String signature uses independent per-call reference tokens, JNI
UTF-16 and modified UTF-8 payloads, and borrow/release obligations
for each nullable String (the same bounds per argument). The host
checks actual JVM IsSameObject identity, not content equality. Alias
references still get distinct local handles; equal content need not
imply identity. Both argument and class handles expire at return.
Other four-argument or arbitrary reference signatures are unsupported.

Object arguments are intentionally narrower than full JNI: null or an
actual object whose exact JVM class appears in the admitted declaring
class plan. The host checks the real receiver and argument classes
and actual IsSameObject alias relationship. Guest receiver and argument
local references remain distinct, but IsSameObject correctly identifies
the same underlying object or class. The guest can obtain and delete
local class tokens, not inspect arbitrary Java objects or return Java
references. Foreign object classes, arrays, arbitrary JNI callbacks
and retaining guest references across calls remain unsupported. This
profile is not a general JVM object model.

### Scoped managed Surface native presentation

The explicit `--installed-general-surface` launch profile additionally
admits `(Landroid/view/Surface;)I` and requires a trusted installed
renderer command. The actual final Java Surface object must be nonnull
and have a valid runtime-owned generation and geometry snapshot; the
host reads that one coherent long through actual HotSpot JNI, not
app-supplied width/height or native pointers. The guest receives a distinct
call-scoped object token and the checked generation/dimensions only.
The real installed Android shim creates/owns the native backing for
that scope and refuses wrong or leaked ANativeWindow handles. Actual
app EGL/GLES operations execute on the bounded Mesa renderer, and the
native-window posted bytes must match its readback. The native scope
must end successfully before the guest returns its actual integer result.
The host rechecks the same managed Surface's snapshot before the method
returns, so release or geometry change during presentation invalidates
the staged frame. The supervisor publishes a staged `frame.rgba` and
`surface.txt` receipt only after one complete native frame and both the
JVM and isolated ARM64 worker finish cleanly. No frame is invented or
published on invalid, retired, unrecognized, or changed Surfaces.

This first profile supports one scoped native frame in a managed
lifecycle, not persistent EGL handles across native calls, arbitrary
Surface pointers, multiple frames or game-engine presentation.

### Primitive array arguments and actual reference returns

The multi-class profile additionally admits `([B)V`, `([I)V`,
`()[B`, `()[I`, `([B)[B`, and `([I)[I`. Actual HotSpot array
arguments must have the exact admitted primitive-array class and are
copied with checked JNI array-length/region APIs (maximum 4096 byte or
1024 int elements). The isolated native call receives a scoped array
token and typed region operations: GetArrayLength,
GetByteArrayRegion/SetByteArrayRegion, and
GetIntArrayRegion/SetIntArrayRegion. Bounds and reference type/lifetime
are checked. Guest NewByteArray/NewIntArray are bounded to one
zero-initialized local allocation of the expected return type per
native call. A null return, original still-live input array token, or
still-live guest-created array token is the only supported reference
return. Unknown, stale, wrong-type tokens fail the entire native call.

The guest's verified successful return receipt transfers actual array
contents and input mutation through the same private session, without
logging payloads or transferring live JVM pointers. HotSpot applies
writeback with its real SetArrayRegion APIs and either returns the
original actual JNI array reference, returns null, or constructs and
fills a real Java primitive array through NewByteArray/NewIntArray.
Input and created array class tokens remain scoped to the invocation
and are revoked at return. No object arrays, arbitrary heap references,
pins or Java array-element pointer borrowing across calls are
implemented by this bounded profile.

### Scoped current-package native AAsset service

The explicit `--installed-general-assets` profile admits
`(Landroid/content/res/AssetManager;)I`. The real JNI argument must
be the exact final framework class and the currently owned, still-open
package AssetManager, verified by the trusted managed process on its
owner thread. App-created managers, null, retired managers and foreign
backends are refused; an actual Java pointer is never copied into the
ARM64 address space.

Only this declared profile inherits the independent authenticated
native broker endpoint. The supervisor validates the class/declaration
plan before spawning that guest; scalar and Surface profiles continue
to close the unused peer. The trusted native worker starts the
session using the broker's actual readiness handshake before the
signed module's JNI_OnLoad. Each checked Java AssetManager argument
opens and closes a distinct guest scope with the actual native AAsset
manager/file/directory API, using the same signed installed package
broker as Java. The host rechecks the live current-manager identity
when the native call returns. Leaked file/directory handles are revoked
and scope cleanup failure rejects the call. The worker must complete
at least one real scope and receive the broker's terminal END
acknowledgement before the supervisor records clean completion.
There is no filesystem search, fabricated manager, or native access
to an app-supplied AssetManager backend.

This initial native-asset profile is independent of the scoped
Surface presentation profile; combined streaming/render sessions and
arbitrary Java object/AssetManager methods remain unsupported.

### Actual String reference returns

The installed multi-class declaration profile also admits
`()Ljava/lang/String;` and `(Ljava/lang/String;)Ljava/lang/String;`.
The guest can construct one bounded current-call local String through
JNI NewString (UTF-16) or NewStringUTF (modified UTF-8). Both encodings
are strictly checked, preserving embedded U+0000, surrogate pairs and
individual UTF-16 code units while refusing malformed/overlong or
ordinary four-byte UTF-8 encodings. Bounded copy/release APIs apply to
both input and created Strings; local Class and object identity tokens
are separate. The native return must be null, the actual still-live
incoming String token, or the still-live guest-created String token.
Borrowed characters must be released before return; stale and unrelated
references fail the session.

The isolated supervisor transfers the actual checked new String's
UTF-16 and modified UTF-8 representations without logging content.
HotSpot returns the actual incoming JNI reference for alias or actual
null, or constructs a new real JVM String with JNI NewString or
NewStringUTF respectively. The runtime checks both actual JNI
representations of that new object before returning it to the Java
caller. This does not provide arbitrary Java objects, global
guest references, or additional JNI callbacks.

### Actual JNI thread attachment and ownership

The explicit `--installed-general-threads` profile admits the existing
bounded primitive signatures only. The guest JavaVM GetEnv distinguishes
the actual Bionic owner pthread from unattached native workers and reports
JNI_EDETACHED for the latter. The owner JNIEnv must never be used from
another thread; every supported owner JNI slot verifies the actual
environment and thread identity before accessing scoped state. JNI
AttachCurrentThread with default/null attachment arguments allows one
native guest worker at a time during an active admitted primitive call.
The app must join its workers before returning from that call. Admission
and call closure use one atomic epoch-tagged lease: a claim captured
in a closed or previous call cannot become active in a later call.
A distinct per-attachment restricted guest JNIEnv is issued only after
the host creates a real native thread, attaches it to the actual HotSpot
JavaVM, and verifies actual GetEnv and JVM identity. Worker GetVersion
uses that real attached environment's reported version and GetJavaVM
returns the corresponding guest VM proxy, not a host pointer.

The guest and host both require matching detach and clean completion.
The host detaches on the same native thread, verifies GetEnv is detached,
and joins it; leaked or wrong-thread owner environments refuse the
whole native call and cannot publish a frame. At most 64 actual worker
leases per installed session are supported; the app must complete at
least one full attach/detach cycle in this profile. The host's owner
JavaVM is independently obtained through the actual JNIEnv GetJavaVM
and GetEnv before registration.

This is a deliberately restricted JNI worker interface (GetVersion,
GetJavaVM, invocation attachment APIs), not arbitrary Java callbacks on
guest threads, worker-local Java objects, daemon attach, thread names or
JavaVM attachment group arguments, or concurrent render/audio/asset
profile execution. No arbitrary guest JNIEnv or host pointer is shared
with another process.


### Typed service callback variants

The signed installed service profiles now also admit exact
`(Landroid/content/res/AssetManager;)V`, `(Landroid/view/Surface;)V`,
`(ILandroid/view/Surface;)V`, and `(ILandroid/view/Surface;)Z`
descriptors. Service capabilities are selected from the verified
declaration inventory rather than requiring a particular int-returning
method. They still require their explicit compatible launch profile.
The int accompanying a Surface is a separate signed 32-bit app
argument; the generation, width and height come exclusively from the
actual final managed Surface snapshot. Void results carry no value;
boolean results must be canonical JNI 0 or 1. These methods preserve
real package manager identity, actual Surface identity and geometry,
per-call revocation and all pre/post validation. A Surface call still
must actually present through its bounded scoped EGL/ANativeWindow
route; no-present or retained-window lifecycle callbacks are not yet
supported. Unsupported declarations and invalid/stale service
references continue to refuse the session.

### Scoped actual app Java method callbacks

The explicit `--installed-general-callbacks` profile permits only
the existing bounded primitive native declarations and is separate
from graphics, native assets, audio and worker-thread profiles.
During a nonstatic native call, a guest may obtain the actual receiver
class token through GetObjectClass and look up a public, ordinary
instance method declared **on that exact admitted app class**.
The trusted host verifies the real declared Java method and obtains
the actual HotSpot jmethodID. Inherited, static, synthetic/bridge,
abstract, native, nonpublic and unsupported signatures refuse.
Only `()V`, `()I`, `(I)V` and `(I)I` are admitted, via
GetMethodID and the correctly typed CallVoidMethodA or CallIntMethodA.
The real Java receiver is the current native frame's actual instance;
no host JVM pointer crosses the transport. At most eight scoped method
lookups and 32 lookup/invoke controls are permitted per call.
Method tokens expire at return, arbitrary class lookup, other Java
objects, reflection through JNI, worker callbacks, exceptions and
reentrant native calls are outside this profile and cannot publish a
successful session. Public Android services are not exposed by this
generic callback path.

### Combined persistent services with scoped application callbacks

The explicitly selected installed combined persistent callback profile
(mode 13) composes the separately admitted persistent Surface, native
AssetManager and asynchronous OpenSL services with the scoped owner-instance
Java callback protocol. Lookup and invocation remain legal only during an
ordinary **primitive, nonstatic native call** on its actual owner receiver;
service-argument calls, worker threads, arbitrary Java objects and reentrant
native calls do not gain callback authority. Modes 11 and 12 retain their
existing service-only and primitive-only behavior, respectively. The
separate authenticated service pipes and all lifecycle, retirement and
joint-publication checks are unchanged.
