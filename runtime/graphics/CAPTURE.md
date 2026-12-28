# Offline GLES capture

Run `bash runtime/graphics/test-capture.sh` on Linux to check the capture and
readback path with a generated triangle. It needs a C and C++ compiler, Mesa
EGL and GLES development files, Bubblewrap and Python 3.

For the diagnostic combined Android runtime, build a separate registry with
`bash runtime/graphics/build-capture.sh COMBINED_REGISTRY NEW_DIR RUST_LLD BIONIC_ROOT`.
The input must already support loading libGLESv2 and creating the probe EGL
surface. Use NEW_DIR as the combined registry for the signed APK run. Save
stderr to a private file. It can contain app shader source and texture data.

Run `bash runtime/graphics/replay-capture.sh LOG OUTPUT.ppm` to replay the
recorded calls in an isolated Mesa software context. Append a draw number to
select a specific draw. Set DDB_REPLAY_WIDTH and DDB_REPLAY_HEIGHT to match
the guest viewport (default 64 by 64). Existing files are never overwritten.

This diagnostic captures a single command stream for up to 9,000 draws with
a 112 MiB binary payload budget. Guest queries still use simulated capabilities
and shader status. Some calls are ignored, including 3D uploads.
Use the output to diagnose what reached the captured GLES entry points.
Successful replay alone cannot establish that the guest received correct
driver responses or that the app reached its menu.
