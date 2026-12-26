target triple = "aarch64-unknown-linux-gnu"

declare ptr @dlopen(ptr, i32)
declare ptr @dlsym(ptr, ptr)
declare ptr @dlerror()
declare i32 @puts(ptr)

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
  %result = call i32 %function(ptr null, ptr null, i32 17)
  %correct = icmp eq i32 %result, 42
  br i1 %correct, label %success, label %wrong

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

@filename = private unnamed_addr constant [25 x i8] c"/fixture/libddb_probe.so\00"
@symbol = private unnamed_addr constant [49 x i8] c"Java_org_northloop_ddb_ProbeActivity_nativeProbe\00"
@passed = private unnamed_addr constant [40 x i8] c"DDB_AARCH64_JNI_ABI_DT_NEEDED_RESULT=42\00"
@unexpected = private unnamed_addr constant [36 x i8] c"DDB_AARCH64_JNI_ABI_RESULT_MISMATCH\00"
