// Only the actual admitted receiver's declared ordinary methods are legal.
// Java method IDs and references remain in its real HotSpot owner frame.
use super::{abi, g, Env, Handle, LocalRef, no_exception};
use std::{ffi::CString, ptr};
use std::io::Write;

#[derive(Clone, Copy)]
struct Method { id: Handle, kind: usize }

pub(super) struct Callbacks {
    methods: [Option<Method>; g::MAX_CALLBACK_METHODS],
    count: usize,
    controls: usize,
}
impl Callbacks {
    pub(super) fn new() -> Self {
        Self { methods: [None; g::MAX_CALLBACK_METHODS], count: 0, controls: 0 }
    }
    pub(super) unsafe fn handle(
        &mut self, env: *mut Env, owner: Handle, receiver: Handle, line: &[u8], writer: &mut impl Write,
    ) -> Option<()> {
        if self.controls == g::MAX_CALLBACK_CONTROLS { return None; }
        self.controls += 1;
        let request = g::CallbackRequest::parse(line)?;
        let table = abi::table(env)?;
        if !no_exception(table, env) { return None; }
        match request {
            g::CallbackRequest::Lookup { slot, kind, name } => {
                if slot != self.count { return None; }
                let name = CString::new(name).ok()?;
                let signature = g::CALLBACK_SIGNATURES[kind];
                if declared(env, owner, &name, signature).is_none() {
                    eprintln!("DDB JNI callback declaration refused: not a public ordinary declared app method");
                    return None;
                }
                let id = table.get_method_id?(env, owner, name.as_ptr(), signature.as_ptr().cast());
                if id.is_null() || !no_exception(table, env) { return None; }
                self.methods[slot] = Some(Method { id, kind });
                self.count += 1;
                super::super::request(writer, &format!("CALLBACK_METHOD {slot}")).ok()
            }
            g::CallbackRequest::Invoke { slot, kind, value } => {
                let method = self.methods[slot]?;
                if method.kind != kind { return None; }
                let args = [JValue { int: value }];
                let argument = if kind >= 2 { args.as_ptr().cast() } else { ptr::null() };
                let result = if kind % 2 == 1 {
                    table.call_int_method_a?(env, receiver, method.id, argument)
                } else {
                    table.call_void_method_a?(env, receiver, method.id, argument);
                    0
                };
                if !no_exception(table, env) {
                    eprintln!("DDB JNI callback Java exception: session refused");
                    return None;
                }
                super::super::request(writer, &format!("CALLBACK_VALUE {slot} {result}")).ok()
            }
        }
    }
}

#[repr(C)]
union JValue { object: Handle, int: i32, align: i64 }

unsafe fn declared(env: *mut Env, owner: Handle, name: &CString, signature: &[u8]) -> Option<()> {
    let table = abi::table(env)?;
    let bootstrap = table.find_class?(env, b"ddb/runtime/NativeBootstrap\0".as_ptr().cast());
    if bootstrap.is_null() { return None; }
    let bootstrap = LocalRef { table, env, reference: bootstrap };
    let method = table.get_static_method_id?(env, bootstrap.reference,
        b"ddbIsDeclaredCallback\0".as_ptr().cast(), b"(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;)Z\0".as_ptr().cast());
    if method.is_null() || !no_exception(table, env) { return None; }
    let java_name = table.new_string_utf?(env, name.as_ptr());
    if java_name.is_null() { return None; }
    let java_name = LocalRef { table, env, reference: java_name };
    let java_signature = table.new_string_utf?(env, signature.as_ptr().cast());
    if java_signature.is_null() { return None; }
    let java_signature = LocalRef { table, env, reference: java_signature };
    if !no_exception(table, env) { return None; }
    let args = [JValue { object: owner }, JValue { object: java_name.reference }, JValue { object: java_signature.reference }];
    let result = table.call_static_boolean_method_a?(env, bootstrap.reference, method, args.as_ptr().cast());
    (result == 1 && no_exception(table, env)).then_some(())
}
