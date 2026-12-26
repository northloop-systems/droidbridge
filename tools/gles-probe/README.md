# Authored signed APK: Bionic EGL/GLES3 draw

Add `--gles` after the pinned Bionic fixture directory in
[`tools/integrated-boot/run-fixture.sh`](../integrated-boot/README.md).
This mode uses the same authored signed APK, but its single ARM64 JNI library
features a real graphics call before returning to the Activity. The two DDB
graphics shim libraries are separately built and provided by the sandbox, not
included as arbitrary input in the APK. The APK contains no user code.

1. The pinned real Android 14 linker dynamically loads the authored library
   from the signed APK. It imports DDB's fixed `libEGL.so` and
   `libGLESv3.so`. The managed call first completes the live HotSpot
   `GetVersion` callback through the existing Rust supervisor.
2. On the same native call, the AArch64 code issues eleven typed EGL/GLES
   requests over its tightly bounded pipe. Handles and attributes are
   restricted to this fixture; guest pointers and shaders are never forwarded.
3. The independently sandboxed Rust host backend uses the installed
   [Mesa EGL](https://docs.mesa3d.org/egl.html) and
   [Khronos EGL](https://registry.khronos.org/EGL/sdk/docs/man/html/start.html)
   API. It requests a 32×24 pbuffer with at least eight bits per color component
   on a surfaceless EGL 1.5 display (the config component sizes are not queried),
   makes its OpenGL ES 3 context current, compiles and links the authored
   shader pair, performs a real `glDrawArrays` triangle, reads RGBA8 pixels
   and swaps the offscreen pbuffer. This is not a physical display swap. The guest then requests explicit context/surface destruction
   and display termination. Mesa llvmpipe is required; no framebuffer, device
   GPU or desktop window is opened.
4. The JNI result returns to the Activity only after the complete graphics
   exchange succeeds. The host compares every graphics pixel with an
   independent pixel-center oracle (150 shaded pixels, 618 background).
   The three subsequent Bionic native-window posts must return these exact
   GLES bytes, not the separate Rust Canvas reference image.

Wrong or out-of-order requests cannot produce output. The test deliberately
changes the triangle draw count, checks the actual host rejection, and requires
neither an Activity frame nor a GLES artifact. A second control removes the
authored GLES shim and requires Bionic to refuse the APK JNI library. Existing
missing-JNI, missing-libandroid and missing-liblog controls remain required.

This validates an authored fixed call sequence, **not** generic EGL/GLES entry
points, arbitrary shaders/resources, Android window surfaces, application
render threads, actual hardware, ART, Unity or game startup. Build and execute
only the generated signed fixture; no protected game files are mounted.
