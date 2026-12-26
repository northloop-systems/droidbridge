target triple = "aarch64-unknown-linux-gnu"

declare i32 @ddb_configuration_driver()
declare i32 @puts(ptr)

define void @_start() naked noreturn {
entry:
  call void asm sideeffect "mov x5, x0\0Aldr w1, [sp]\0Aadd x2, sp, #8\0Amov x6, sp\0Aadr x0, ddb_main\0Amov x3, xzr\0Amov x4, xzr\0Abl __libc_start_main\0Abrk #0", ""()
  unreachable
}

define hidden i32 @ddb_main(i32 %argc, ptr %argv, ptr %environ) {
entry:
  %result = call i32 @ddb_configuration_driver()
  %ok = icmp eq i32 %result, 0
  br i1 %ok, label %success, label %failure

success:
  call i32 @puts(ptr @passed)
  ret i32 0

failure:
  ret i32 %result
}

@passed = private unnamed_addr constant [38 x i8] c"DDB_ARM64_CONFIGURATION_CONTRACT=PASS\00"
