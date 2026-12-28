# Patches

DroidBridge changes no app by itself. A program that uses it can bring a patch
for its app, which runs inside the app: `droidbridge run APP --patch FILE.so`.
The app's own files are not touched.

A patch is a shared library for ARM64 Android. It can use only what it is given
below or brings along; the guest has no libc++ or NDK besides the app's own.

| Export | When it is called |
| --- | --- |
| `int ddb_patch_start(const struct ddb_host *)` | Once, before the first frame. Return 0 to refuse; nothing else is called then. |
| `void ddb_patch_frame(void)` | Before each frame. Optional. |
| `int ddb_patch_key(int code, int meta, int typing)` | When a key goes down, with Android's key code and meta state. `typing` is 1 while a text field is open. Return 1 to hide the key from the app. Optional. |
| `int ddb_patch_submit(void)` | After Enter in a single-line text field, once the app has the text. Return 1 to keep the field open. Optional. |

All calls come from the app's main thread, between frames.

```c
struct ddb_host {
    size_t version;                                            /* 1 */
    void *(*find)(const char *library, const char *symbol);    /* find("libil2cpp.so", "il2cpp_domain_get") */
    void (*log)(const char *text);
    int (*option)(const char *name);                           /* 1 if started with --option NAME */
};
```

Later versions only add fields at the end.
