//! The few things of java.lang that the app needs.
use super::{args::Args, arrays, classes, log::note, methods::{self, method, Method}, pool, Handle};
use core::{ffi::c_char, slice::from_raw_parts};

#[derive(Clone, Copy)]
enum Do { Class, Loader, NewString, Bytes, Nothing }
static METHODS: &[Method<Do>] = &[
    method(c"getClass", c"()Ljava/lang/Class;", Do::Class),
    method(c"getClassLoader", c"()Ljava/lang/ClassLoader;", Do::Loader),
    // Unity passes all its text to Java with these two.
    method(c"<init>", c"([BLjava/lang/String;)V", Do::NewString),
    method(c"getBytes", c"(Ljava/lang/String;)[B", Do::Bytes),
    // The app looks them up, but uses JNI for it.
    method(c"forName", c"(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;", Do::Nothing),
    method(c"loadClass", c"(Ljava/lang/String;)Ljava/lang/Class;", Do::Nothing),
];
pub(super) unsafe fn method_id(name: *const c_char, signature: *const c_char) -> Option<Handle> { methods::find(METHODS, name, signature) }
pub(super) unsafe fn call(object: Handle, method: Handle, args: Args) -> Option<Handle> {
    match methods::get(METHODS, method)? {
        Do::Class => classes::find(c"java/lang/Class"),
        // It is only passed back, so its class can stand for it.
        Do::Loader => classes::find(c"java/lang/ClassLoader"),
        Do::NewString => {
            let bytes = args.handle(0);
            let size = arrays::extra(bytes)?;
            pool::intern_utf8(from_raw_parts(bytes.cast(), size as usize))
        }
        // A string of the pool is also the array of its bytes.
        Do::Bytes => pool::contains(object).then_some(object),
        Do::Nothing => { note("a class was asked for by name"); None }
    }
}
