# OpenGL ES and the window

An app's OpenGL calls leave QEMU as text and are drawn by a program on this computer.

| | |
| --- | --- |
| `capture.c` | the app's `libGLESv2.so`: answers what it can and passes the calls on |
| `live-egl.c` | the app's `libEGL.so` |
| `replay.cpp`, `live.hpp` | the viewer: draws the calls in a window and sends back keys and touches |
| `keys.hpp`, `clipboard.hpp` | its keyboard and clipboard |
| `test-clipboard.sh`, `clipboard-test.cpp` | test the clipboard on an invisible screen |

An X server without a graphics card, such as Xvfb, only draws on the processor. Then the viewer
looks for a graphics card itself, draws there and copies each picture into the window. With
`LIBGL_ALWAYS_SOFTWARE` set, it stays on the processor.

[CAPTURE.md](CAPTURE.md) tells how to look at the calls of an app one by one.
