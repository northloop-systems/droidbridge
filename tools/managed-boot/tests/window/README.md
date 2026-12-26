# Headless window contract

Run on Linux with JDK 21, Android build-tools 35, platform 35, dex2jvm and
unprivileged user/network namespaces. Use the same tools as managed boot.

```sh
bash tools/managed-boot/tests/window/run.sh "$BUILD_TOOLS" "$ANDROID_JAR" "$DEX2JVM_JAR"
```

The Activity compiles against android.jar alone. The test creates a temporary
developer key, verifies the APK signature and translates the signed DEX. The
host checks capacity, reattachment, portrait layout and thread confinement
before driving the manifest Activity. Its touch handler replaces a SurfaceView
while resumed. The pause/resume pair retains the replacement until final stop.

## JNI and graphics handoff

A holder owns one Java Surface per live attachment, with up to 16 live across
the JVM. A generation is process-local and never recycled. Identity stays
stable across geometry changes. The callback supplies RGBA_8888 and dimensions
in pixels (1..128 per axis). A fixed buffer size does not change display size.
The display uses mdpi, natural rotation and a 1:1 pixel/dp ratio. FrameLayout
fills available space for both negative layout sizes. The legacy Canvas command
stream remains a separate fixed 32 by 24 fixture.

JNI must retain the actual Surface reference, validate liveness and bind a
native resource explicitly. Never cast the generation to a handle. Graphics
must stop using the binding before surfaceDestroyed returns. The framework
invalidates the generation on return, including exceptional exits. There is
no ANativeWindow conversion, buffer queue, EGL presentation or native success
path here. Structural mutations during callback dispatch are rejected.
