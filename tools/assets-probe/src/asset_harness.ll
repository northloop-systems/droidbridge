target triple = "aarch64-unknown-linux-gnu"

declare i32 @ddb_check_assets()
declare i32 @puts(ptr)

define void @_start() naked noreturn {
entry:
  call void asm sideeffect "mov x5, x0\0Aldr w1, [sp]\0Aadd x2, sp, #8\0Amov x6, sp\0Aadr x0, ddb_main\0Amov x3, xzr\0Amov x4, xzr\0Abl __libc_start_main\0Abrk #0", ""()
  unreachable
}

define hidden i32 @ddb_main(i32 %argc, ptr %argv, ptr %environ) {
entry:
  %checks = call i32 @ddb_check_assets()
  %valid = icmp eq i32 %checks, 0
  br i1 %valid, label %success, label %failure

success:
  call i32 @puts(ptr @passed)
  ret i32 0

failure:
  ret i32 %checks
}

@passed = private unnamed_addr constant [33 x i8] c"DDB_ASSET_READ_SEEK_EOF_ABI=PASS\00"
