target triple = "aarch64-unknown-linux-gnu"

declare ptr @dlopen(ptr, i32)
declare ptr @dlsym(ptr, ptr)
declare ptr @dlerror()
declare i32 @puts(ptr)
declare i64 @ddb_bridge_invoke(ptr, i32, i32)

define void @_start() naked noreturn {
entry:
  call void asm sideeffect "mov x5, x0\0Aldr w1, [sp]\0Aadd x2, sp, #8\0Amov x6, sp\0Aadr x0, ddb_main\0Amov x3, xzr\0Amov x4, xzr\0Abl __libc_start_main\0Abrk #0", ""()
  unreachable
}

define hidden i32 @ddb_main(i32 %argc, ptr %argv, ptr %environ) {
entry:
  %lib = call ptr @dlopen(ptr @filename, i32 2)
  %loaded = icmp ne ptr %lib, null
  br i1 %loaded, label %lookup, label %error

lookup:
  %function = call ptr @dlsym(ptr %lib, ptr @symbol)
  %found = icmp ne ptr %function, null
  br i1 %found, label %call, label %error

call:
  ; A real (synthetic) JNI environment and caller are created in the Rust driver.
  %normal = call i64 @ddb_bridge_invoke(ptr %function, i32 17, i32 0)
  %old_version = call i64 @ddb_bridge_invoke(ptr %function, i32 17, i32 1)
  %empty_slot = call i64 @ddb_bridge_invoke(ptr %function, i32 17, i32 2)
  %null_class = call i64 @ddb_bridge_invoke(ptr %function, i32 17, i32 3)
  %ok_version = icmp eq i64 %normal, 4294967338
  %bad_version = icmp eq i64 %old_version, 8589934391
  %bad_slot = icmp eq i64 %empty_slot, 4294967094
  %bad_class = icmp eq i64 %null_class, 4294967093
  %a = and i1 %ok_version, %bad_version
  %b = and i1 %bad_slot, %bad_class
  %ok = and i1 %a, %b
  br i1 %ok, label %success, label %wrong

success:
  call i32 @puts(ptr @passed)
  ret i32 0

wrong:
  call i32 @puts(ptr @unexpected)
  ret i32 4

error:
  %diagnostic = call ptr @dlerror()
  %has_diagnostic = icmp ne ptr %diagnostic, null
  br i1 %has_diagnostic, label %emit, label %no_diagnostic

emit:
  call i32 @puts(ptr %diagnostic)
  ret i32 3

no_diagnostic:
  ret i32 3
}

@filename = private unnamed_addr constant [29 x i8] c"/fixture/libddb_jni_guest.so\00"
@symbol = private unnamed_addr constant [49 x i8] c"Java_org_northloop_ddb_ProbeActivity_nativeProbe\00"
@passed = private unnamed_addr constant [68 x i8] c"DDB_NONNULL_JNI_GETVERSION_CALLBACK=1 RESULT=42 NEGATIVE_CONTROLS=3\00"
@unexpected = private unnamed_addr constant [37 x i8] c"DDB_NONNULL_JNI_CALLBACK_TEST_FAILED\00"
