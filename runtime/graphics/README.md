# Signed ARM64 Bionic GLES3 fixture

Run the [integrated fixture](../../tools/integrated-boot/README.md) with the pinned
Bionic root and `--gles`. Add `--interaction --audio` for the touch, resize and
audio regression. Both run locally with surfaceless EGL and Mesa llvmpipe.

The signed APK's [native code](src/triangle_guest.rs) supplies GLSL ES 3.00
source, an interleaved position/color buffer and an unsigned-short index
buffer. It calls the NDK GLES ABI through the separately built sandbox shims.
The graphics transport copies source and buffer bytes. Pointer arguments for
vertex attributes and indices are byte offsets into bound buffers. Guest
addresses never cross the pipe.

The [renderer](src/pipeline.rs) compiles, links and draws with Mesa. The app
queries actual status and logs, including a bad shader and a failed link
repaired by attaching the missing fragment shader. Compile and link failures
are separate from API errors. The app checks truncated and zero-size log
reads, invalid enums, sizes, object types, deleted names, missing bindings,
index range and vertex fetch bounds. An independent control corrupts the draw
count and requires GL_INVALID_VALUE with no published frame.

The single-frame oracle checks every top-down RGBA8 pixel of a 32×24 pbuffer.
Two triangles cover a 20×15 rectangle with 20 interpolated red values. The
first index is deliberately outside the vertex buffer and the draw skips it.
The interaction oracle checks four triangle images with app-supplied positions
across touch and a 40×30 pbuffer replacement on the same context. The Bionic
native-window probe compares its posts byte for byte with Mesa readback.

## Supported subset

- One rendering thread, one unshared ES3 context per renderer. Names are
  context-local, typed and never recycled. Mesa retains attached shaders and
  the current program after deletion until their references go away. Buffer
  deletion clears bindings and invalidates captured attribute sources.
  Explicit EGL teardown releases remaining resources, including on early exit.
- Up to 1,024 GLES calls per renderer, 64 live objects including at most 32
  buffers, 16 source strings per upload and 16 KiB per source, log or buffer.
  Null buffer data allocates zeroed storage. The shim retains the first API
  error until glGetError consumes it.
- Explicit GLSL attribute locations, 16 float attribute slots, array and
  element buffers, glDrawArrays and glDrawElements with unsigned byte, short
  or int indices. The host checks every enabled attribute against the highest
  referenced vertex before drawing. Client arrays, textures, multithreading
  and arbitrary APK execution are outside this fixture.

Run the host bounds and framing tests independently with

```sh
rustc --edition 2021 --test runtime/graphics/src/host.rs -o target/gles-tests
target/gles-tests
```
