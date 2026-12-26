target triple = "aarch64-unknown-linux-gnu"

declare i32 @ddb_native_window_driver(ptr)
declare i64 @write(i32, ptr, i64)

define void @_start() naked noreturn {
entry:
  call void asm sideeffect "mov x5, x0\0Aldr w1, [sp]\0Aadd x2, sp, #8\0Amov x6, sp\0Aadr x0, ddb_main\0Amov x3, xzr\0Amov x4, xzr\0Abl __libc_start_main\0Abrk #0", ""()
  unreachable
}

define hidden i32 @ddb_main(i32 %argc, ptr %argv, ptr %environ) {
entry:
  %pixels = alloca [60 x i8], align 16
  %result = call i32 @ddb_native_window_driver(ptr %pixels)
  %ok = icmp eq i32 %result, 0
  br i1 %ok, label %emit, label %failure

emit:
  %n = call i64 @write(i32 1, ptr %pixels, i64 60)
  %complete = icmp eq i64 %n, 60
  %status = select i1 %complete, i32 0, i32 20
  ret i32 %status

failure:
  ret i32 %result
}
