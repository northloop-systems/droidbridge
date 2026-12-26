target triple = "aarch64-unknown-linux-gnu"

declare i32 @ddb_guest_render(ptr, ptr, i64)
declare i64 @read(i32, ptr, i64)
declare i64 @write(i32, ptr, i64)

define hidden i32 @ddb_fixture_main(i32 %argc, ptr %argv, ptr %environ) {
entry:
  %input = alloca [3072 x i8], align 16
  %output = alloca [3072 x i8], align 16
  %extra = alloca i8
  br label %read_next

read_next:
  %position = phi i64 [0, %entry], [%next, %read_advance]
  %slot = getelementptr i8, ptr %input, i64 %position
  %remaining = sub i64 3072, %position
  %n = call i64 @read(i32 0, ptr %slot, i64 %remaining)
  %positive = icmp sgt i64 %n, 0
  br i1 %positive, label %read_advance, label %size_error

read_advance:
  %next = add i64 %position, %n
  %finished = icmp eq i64 %next, 3072
  br i1 %finished, label %check_exact, label %read_next

check_exact:
  %trailing = call i64 @read(i32 0, ptr %extra, i64 1)
  %eof = icmp eq i64 %trailing, 0
  br i1 %eof, label %render, label %size_error

render:
  %result = call i32 @ddb_guest_render(ptr %input, ptr %output, i64 3072)
  %ok = icmp eq i32 %result, 0
  br i1 %ok, label %emit, label %render_error

emit:
  %wrote = call i64 @write(i32 1, ptr %output, i64 3072)
  %complete = icmp eq i64 %wrote, 3072
  %status = select i1 %complete, i32 0, i32 20
  ret i32 %status

size_error:
  ret i32 21

render_error:
  ret i32 %result
}
