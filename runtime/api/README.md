# Completing Android's classes

Android has thousands of classes, and an app may use any of them. DroidBridge has its own
version of those that matter most, in [`runtime/android`](../android/README.md). This
program adds the rest when a release is built:

    CompleteApi android.txt CLASSES

`android.txt` is Google's list of all public classes, methods and constants. `CLASSES` is the
folder with DroidBridge's own compiled ones, which gets

- each class of the list that it does not have,
- each method, field and interface that one of its own classes lacks,
- the right to override what Android lets apps override.

What is added does nothing: it answers `null`, 0 or, for a class that answers with its own
kind, itself. The log says once that the app used it: `DDB does not have android.app.NotificationChannel.setShowBadge`.
That is the place to look when an app does not work.

The program also stops the build where a class of DroidBridge's own is not as in the list:
another class above it, or another value of a constant.

It reads and writes class files with the library that Java 21 has for itself, which is why
it needs `--add-exports`.
