target triple = "aarch64-linux-android"

declare i32 @ddb_companion_value()

define i32 @Java_org_northloop_ddb_ProbeActivity_nativeProbe(ptr %jni_env, ptr %jni_class, i32 %input) {
entry:
  %base = tail call i32 @ddb_companion_value()
  %result = add i32 %base, %input
  ret i32 %result
}
