# OpenGL ES and the window

An app's OpenGL calls leave QEMU as text and are drawn by a program on this computer.

| | |
| --- | --- |
| `capture.c` | the app's `libGLESv2.so`: answers what it can and passes the calls on |
| `live-egl.c` | the app's `libEGL.so` |
| `replay.cpp`, `live.hpp` | the viewer: draws the calls in a window and sends back keys and touches |
| `keys.hpp`, `clipboard.hpp` | its keyboard and clipboard |
| `src` | an older way that draws a few pictures without a window |

[CAPTURE.md](CAPTURE.md) tells how to look at the calls of an app one by one.
