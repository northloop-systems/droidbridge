# Authored Activity JNI bridge

The signed managed-boot runner uses this module after package admission and the
Activity's normal startup sequence. `bindBridge()` receives the actual class
from HotSpot after startup and initiates the supervisor handshake. AArch64
`JNI_OnLoad` uses the typed JavaVM/GetEnv and JNIEnv/RegisterNatives ABI. The
guest method is selected by the single validated registration record, not by
an exported static method name. The host checks the static method descriptor
and registers its same-signature trampoline with HotSpot. A failed handshake
rejects the session and no frame is published.

Every Activity call passes a real Java String into the trampoline. The guest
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
