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

Use [the existing signed package runner](../integrated-boot/README.md) for
the complete SDK, DEX, signature, Bionic, GLES and audio validation. Any
source-to-HotSpot check built with javac and local authored manifest reports
exercises the identical Activity and native protocol but cannot count as a
signed-APK or DEX regression run.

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
