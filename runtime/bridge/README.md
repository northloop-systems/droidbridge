# The bridge between Java and the ARM64 side

An app's Java code runs in a JVM, its native libraries run in QEMU. Four programs
connect them:

| | |
| --- | --- |
| `src/supervisor.rs` | starts both sides and carries what they say (`relay.rs`, `side.rs`) |
| `src/host.rs` | a JNI library in the JVM: registers the app's native methods and passes calls on |
| `src/guest.rs` | the ARM64 program that loads the app's library and gives it a JNI environment |
| `src/installed_*.rs` | parts of Android's libraries that need the bridge: windows, assets, logs |

`src/abi.rs` has the JNI types and the messages, for both sides.

## A session

1. Java loads the app's library. `NativeBootstrap` compares the native methods of the
   app's classes with those the launcher found in the APK, and sends them as a plan:
   the number of classes and methods, then each on a line.
2. The ARM64 side loads the library, calls its `JNI_OnLoad` and checks that it
   registers what is in the plan. Then it says `GENERAL_READY`, and the JVM registers
   the methods too.
3. Each call of a native method becomes a line with its number and arguments. Text and
   arrays follow as hexadecimal numbers. The answer is `GENERAL_RESULT` with the result.
4. At the end each service confirms that it is done.

No address or reference of one side ever reaches the other. Each side checks every
message, and an unexpected one ends the app.

Assets have their own pipes, files 3 and 4 of each side. Sound goes from the ARM64 side
straight to the launcher, through the pipe `/ddb-live/audio`.

## Tests

`tests/guest` runs the ARM64 side as a normal program with a pretend game (`tests/game`).
`host` does so with the JVM side in a real Java, and needs Java 21 or newer; `supervisor`
runs that program between two stand-ins. `jni` and `surface` are packages for the tests
of `src/abi.rs` and `src/installed_surface.rs`. All of them run with `cargo test --workspace`.
