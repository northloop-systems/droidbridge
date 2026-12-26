# Native installed ALooper

Both installed NDK profiles expose the native ALooper entry points from the
trusted `libandroid.so`. The guest's pthread thread-local state owns one
Looper; bounded registrations use actual Bionic/Linux poll and an eventfd
for wakeups. Ready callback registrations execute on the polling thread;
zero return unregisters the matching registration, not a replacement.
Noncallback results carry the real ready fd/flags and opaque caller data.
Application descriptors are never opened or closed by the Looper. Callers
must unregister a descriptor before closing or reusing its numeric fd;
registration serials protect explicit replacement, not external fd reuse.
Explicit acquires keep a retired handle alive until release; a thread
exit revokes its registrations. Wake descriptors are closed on destruction.

The bounded profile permits at most 16 live Loopers and 32 registrations per
Looper. It refuses invalid handles, recursive polls and unsupported options;
does not implement Android's unrelated Binder, message-queue or Java/NDK Looper
identity integration. Poll uses level-triggered Linux semantics; it is not a
claim of complete AOSP epoll behavioral equivalence. ALooper_pollAll is a
legacy finite-time callback loop; prefer pollOnce for explicit wakes.

The existing `tools/managed-boot/tests/external-native/run.sh --ndk` authored
signed test resolves the real libandroid registry, exercises fd/ident/data,
callback removal, no-event timeout, explicit wake, a real second pthread
waking the owner and stale thread Looper refusal, then produces the existing
signed Activity frame. No third-party APK or fabricated Android result.
