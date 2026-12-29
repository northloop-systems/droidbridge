# Android's Java classes

`src/android` has the classes of Android that apps use, as far as DroidBridge has them.
They are written for DroidBridge and follow Android's public documentation. Everything
else of Android's list of classes is [added by the build](../api/README.md): it does
nothing, and the log says once that the app used it (`DDB does not have ...`).

`src/ddb` is what is behind them:

| | |
| --- | --- |
| `InstalledLauncher` | starts the app, from the files that the launcher prepared |
| `Manifest`, `XmlReport`, `ResourceReport` | read what aapt2 printed about the APK |
| `ManagedProcess`, `AppContext` | create the Application, its providers and its Activity, in Android's order |
| `AppStorage`, `Preferences` | the app's files, of which one is always either old or new, never half written |
| `NativeLoad`, `NativeBootstrap` | bind the app's native methods to the ARM64 side, see [the bridge](../bridge/README.md) |
| `MainThread` | lets Unity's own thread use the main thread, the only one that may call ARM64 code |
| `ddb.assets` | asks the [asset service](../packages/README.md) for the app's assets |

Names that begin with `ddb` in Android's classes are for DroidBridge only.

The classes are compiled for Java 8, as apps expect no newer language, and run on Java 21.
An app's Java code gets a stack of only 256 KB, and so do the tests.

`runtime/test-java.sh` runs the tests in `tests` and those of `runtime/packages`. Each
test has its own copy of all classes, because an app only starts once in a process.
`runtime/test-java.sh SurfaceView` only runs those with that in their name.
