use std::{ffi::CString, cell::Cell, io::{self, BufRead, Read, Write}, ptr, sync::{OnceLock, atomic::{AtomicBool, Ordering}}, thread::{self, ThreadId}};
use ddb_fixture_jni::{self as abi, Env, Handle, Native, NativeMethod};

mod general_host;

fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    (&mut *reader).take(80).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "incomplete fixture message"));
    }
    line.pop();
    Ok(line)
}

fn request(out: &mut impl Write, text: &str) -> io::Result<()> {
    writeln!(out, "{text}")?;
    out.flush()
}

struct LocalRef<'a> {
    table: &'a Native,
    env: *mut Env,
    reference: Handle,
}

impl Drop for LocalRef<'_> {
    fn drop(&mut self) {
        if let Some(delete) = self.table.delete_local_ref {
            // JNI local on the same thread and inside the current JNI call.
            unsafe { delete(self.env, self.reference) };
        }
    }
}

unsafe fn no_exception(table: &Native, env: *mut Env) -> bool {
    table.exception_check.is_some_and(|check| check(env) == 0)
}

static FINISHED: AtomicBool = AtomicBool::new(false);
static BOOT_OWNER: OnceLock<ThreadId> = OnceLock::new();
thread_local! { static JNI_ACTIVE: Cell<bool> = const { Cell::new(false) }; }

fn enter<T>(call: impl FnOnce() -> T) -> Option<T> {
    JNI_ACTIVE.with(|active| {
        if active.replace(true) { return None; }
        struct Reset<'a>(&'a Cell<bool>);
        impl Drop for Reset<'_> {
            fn drop(&mut self) { self.0.set(false); }
        }
        let _lease = Reset(active);
        Some(call())
    })
}

unsafe fn jni_name(env: *mut Env, table: &Native, value: Handle, max: i32) -> Option<CString> {
    if value.is_null() { return None; }
    let len = table.get_string_utf_length?(env, value);
    if !(1..=max).contains(&len) || !no_exception(table, env) { return None; }
    let borrow = table.get_string_utf_chars?;
    let release = table.release_string_utf_chars?;
    let chars = borrow(env, value, ptr::null_mut());
    if chars.is_null() { return None; }
    let bytes = std::slice::from_raw_parts(chars.cast::<u8>(), len as usize).to_vec();
    release(env, value, chars);
    CString::new(bytes).ok()
}

/// Trusted InstalledLauncher calls this after the admitted Activity completes.
/// The supervisor must first confirm the actual ARM64 process ended cleanly.
#[no_mangle]
pub unsafe extern "system" fn Java_ddb_runtime_NativeBootstrap_completeInstalled(
    env: *mut Env, _class: Handle,
) -> u8 {
    u8::from(enter(|| {
        if BOOT_OWNER.get() != Some(&thread::current().id())
            || FINISHED.swap(true, Ordering::AcqRel) || !no_exception(abi::table(env)?, env) {
            return None;
        }
        general_host::release(env)?;
        let mut reader = io::stdin().lock();
        let mut writer = io::stdout().lock();
        request(&mut writer, "JVM_DONE").ok()?;
        (read_line(&mut reader).ok()?.as_str() == "INSTALLED_ACK").then_some(())
    }).flatten().is_some())
}
