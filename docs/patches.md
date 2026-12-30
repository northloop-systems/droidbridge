# Patches

DroidBridge changes no app by itself. There are two kinds of patch, and an app
can have both:

- A **file patch** changes any files in the app's APKs before it is prepared:
  Java code (`classes.dex`), native code (`.so`), assets, resources, the manifest.
- A **library patch** is loaded into the running app.

## File patches

A file patch works like Paperclip's: it holds only what is different from the
official app, so it can be shared without sharing the app. It is made for one
version of one app, and names the SHA-256 of every file it changes, before and
after. If anything does not match, nothing is patched.

To make one:

```sh
droidbridge unpack App.apkm apks          # check the official app and take its APKs
droidbridge extract apks work             # all their files, as work/base.apk/classes.dex and so on
# change, add or delete files in work, with any tool
droidbridge diff apks work my.ddbpatch
```

To use it, `droidbridge open App.apkm --patch my.ddbpatch`, or step by step:

```sh
droidbridge patch apks patched my.ddbpatch [MORE...]
droidbridge prepare patched app
droidbridge run app
```

Several patches are applied in the order given. They can change different files,
but two patches made from the official app cannot change the same file.

Changing the files breaks the maker's signature, which was checked before. The
patched APKs are signed again with a key that is made for this and thrown away;
`original_signer` in the file `app` still says who made the app.

Java code is changed in its compiled form, so use a tool such as smali to edit
`classes.dex`. It must have a correct checksum, and still define each class once.
Files of more than 1 GB cannot be changed.

A patched Unity game also gets another `unity_app_guid`, so that it does not use
files that it copied into the save before.

A patch is a ZIP file. Its member `patch` lists the app and the changes:

```
format=1
package=com.example.app
version_code=12
version=1.2
signer=SHA-256 of the certificate
change SHA-256-BEFORE SHA-256-AFTER base.apk/classes.dex
add SHA-256-AFTER base.apk/assets/new.png
remove SHA-256-BEFORE base.apk/assets/old.png
```

`data/N` is what line N of the changes, counted from 0, needs: the new file,
compressed by zstd with the old one as its prefix (`zstd --patch-from`).

## Library patches

`droidbridge run APP --patch FILE.so` loads a library that runs inside the app.
The app's own files are not touched. This works for Unity apps only, because the
patch is started by the engine's frames, and there can be one.

A patch is a shared library for ARM64 Android. It can use only what it is given
below or brings along; the guest has no libc++ or NDK besides the app's own.

| Export | When it is called |
| --- | --- |
| `int ddb_patch_start(const struct ddb_host *)` | Once, after the app's first frame, in which its engine gets ready. Return 0 to refuse; nothing else is called then. |
| `void ddb_patch_frame(void)` | Before each frame. Optional. |
| `int ddb_patch_key(int code, int meta, int typing)` | When a key goes down, with Android's key code and meta state. `typing` is 1 while a text field is open. Return 1 to hide the key from the app. Optional. |
| `int ddb_patch_submit(void)` | After Enter in a single-line text field, once the app has the text. Return 1 to keep the field open. Optional. |
| `void ddb_patch_resize(int width, int height)` | After the user gave the window another size, in pixels. Until the app draws at another size, its picture is scaled to fit. Optional. |
| `size_t ddb_patch_output(void *to, size_t room)` | After each frame, to send something out of the app's sandbox. Write at most `room` bytes and return how many, or 0 for nothing. `droidbridge run` copies them to its standard output, unless that is a terminal. A later call continues where this one stopped; it does not come while nobody reads the last piece, so the app never waits. Optional. |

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
