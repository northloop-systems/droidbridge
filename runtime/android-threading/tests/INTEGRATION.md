# In-process Android threading contract (DroidBridge)

The runtime source is in `runtime/android-threading/src/android/os/`. Include these
Java files alongside the existing `tools/managed-boot/api` sources in the **host
compatibility JAR**, compiling to Java 8 bytecode. Do not put these definitions in
the signed fixture's DEX or use the SDK's throwing stubs at runtime.

The managed host main Java thread must bind the Looper **before** constructing
Application, providers, or Activity:

```java
Looper.RuntimeMain main = Looper.prepareMainLooperForRuntime();
Handler mainHandler = new Handler(Looper.getMainLooper());
// Keep the runtime capability private. Start actual startup/lifecycle work on
// this same owner (or post it to mainHandler). A real worker may post here.
// Request stop through main.quitSafely() after the accepted work completes.
Looper.loop();
```

A startup callback may post messages before entering the loop; they are queued,
not executed inline. Dispatch is on the owner only. Preserve native owner-thread
requirements: do not move graphics/JNI calls to a background thread merely to
pump the loop. The runtime's unshared stop capability is thread-safe. The app's
ordinary process-main Looper is forbidden from quitting itself. Main binding is
process-once; new managed sessions use a fresh JVM, never a fake reset.

The implemented subset is local `Handler`, `Looper`, `MessageQueue`,
`Message`, `HandlerThread` and monotonic `SystemClock` scheduling. It supports
immediate, fixed uptime, delayed (negative clamps to zero), and time-zero front
posts; equal nonzero deadlines are FIFO, time zero is newest first. Queue capacity
4096 and idle-handler capacity 64 are hard bounds. A rejected message is consumed,
returns false, and cannot dispatch later. Callbacks/what/token cancellation
matches handler and object identity; null token is wildcard, never crosses a
handler boundary. Each owner thread prepares once. On immediate quit, queued work
is dropped; safe quit drains work due at the cutoff, discards future work, and
refuses new posts. The first quit mode wins. Uncaught callback/preparation errors
propagate on the real owner, close the queue and drop pending work. An interrupted
Java wait is a fail-closed local abort, not Android native poll behavior.
For a plain Java owner that prepares then exits before entering the loop, the
next queue operation observes real thread liveness, clears stranded messages,
and rejects future posts. There is no watchdog; an enqueue concurrent with the
owner's actual exit can have been accepted while it was still alive.
The unshared host shutdown capability is an integration convention, not a
same-JVM reflection or malicious-app isolation boundary.

`HandlerThread` is an actual Java Thread, and the Linux TID is read from
`/proc/thread-self` while alive; no imitation Java ID. Nondefault Android OS
thread priority is explicitly unsupported rather than falsely mapping to Java
priority. The local idle callbacks execute on the owner and are not polled/spun;
a throwing idle callback closes the local loop rather than being swallowed by
Android's system logger. Async message flags are supported, but no native
synchronization barriers or FD event polling are provided. FD polling explicitly
throws. The clock measures an in-process monotonic epoch (not Android boot or
physical device suspend history). Host clock change is denied. The current
`Bundle` shim is reused for local Message data. Parcelable/Parcel/Messenger/Binder,
IPC identity, native thread-policy APIs, framework message logging and unsupported
Android hidden methods are not emulated: callers requiring them fail closed
through absent definitions or explicit exceptions. No fabricated Android services.

Run the owned tests from the repository:

```sh
bash runtime/android-threading/tests/run-threading-contract.sh
DDB_THREADING_REPEAT=20 bash runtime/android-threading/tests/run-threading-contract.sh
```

These execute real Java-thread dispatch, not a fake Android process, user APK,
or Unity. The integrator must separately prove that an actual freshly signed
authored fixture's Application/provider/Activity callbacks, worker post,
and shutdown use this production module correctly.
