target triple = "aarch64-unknown-linux-gnu"
define void @_start() naked noreturn {
entry:
  call void asm sideeffect "mov x5, x0\0Aldr w1, [sp]\0Aadd x2, sp, #8\0Amov x6, sp\0Aadr x0, ddb_fixture_main\0Amov x3, xzr\0Amov x4, xzr\0Abl __libc_start_main\0Abrk #0", ""()
  unreachable
}
