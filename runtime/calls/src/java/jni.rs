//! A real `JNIEnv`. Its functions are found by number, as the app names them so too.
use crate::link::jni::*;
use std::{ffi::{c_void, CStr}, mem::transmute, ptr};

/// A reference of Java's, or null.
#[derive(Clone, Copy, PartialEq)]
#[repr(transparent)]
pub struct Object(pub u64);
impl Object { pub const NONE: Self = Self(0); }

#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Env(*const *const usize);
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Vm(*const *const usize);

type Four = extern "system" fn(Env, u64, u64, u64, u64) -> u64;
impl Env {
    fn function(self, number: usize) -> usize {
        // SAFETY: Java gave this, with a table of all functions.
        unsafe { (*self.0).add(number).read() }
    }
    /// Call a function that takes up to four numbers.
    ///
    /// # Safety
    /// It is one like this, and may be called with these.
    pub unsafe fn plain(self, number: usize, [a, b, c, d]: [u64; 4]) -> u64 {
        // SAFETY: The caller promises this. More arguments than it takes do nothing.
        let function = unsafe { transmute::<usize, Four>(self.function(number)) };
        function(self, a, b, c, d)
    }
    /// As above, for one that gives a `float` or a `double`.
    ///
    /// # Safety
    /// As above. The kind is that of the result.
    pub unsafe fn plain_of(self, kind: u8, number: usize, all: [u64; 4]) -> u64 {
        let [a, b, c, d] = all;
        // SAFETY: The caller promises this.
        unsafe {
            match kind {
                b'F' => transmute::<usize, extern "system" fn(Env, u64, u64, u64, u64) -> f32>(self.function(number))(self, a, b, c, d).to_bits().into(),
                b'D' => transmute::<usize, extern "system" fn(Env, u64, u64, u64, u64) -> f64>(self.function(number))(self, a, b, c, d).to_bits(),
                b'Z' => self.plain(number, all) & 0xff,
                _ => self.plain(number, all),
            }
        }
    }
    /// Set a field of this kind.
    ///
    /// # Safety
    /// As above.
    pub unsafe fn set(self, kind: u8, number: usize, object: u64, field: u64, value: u64) {
        // SAFETY: The caller promises this.
        unsafe {
            match kind {
                b'F' => transmute::<usize, extern "system" fn(Env, u64, u64, f32)>(self.function(number))(self, object, field, f32::from_bits(value as u32)),
                b'D' => transmute::<usize, extern "system" fn(Env, u64, u64, f64)>(self.function(number))(self, object, field, f64::from_bits(value)),
                // C expects that small numbers fill the register.
                b'Z' => { self.plain(number, [object, field, u64::from(value & 0xff != 0), 0]); }
                b'B' => { self.plain(number, [object, field, value as i8 as u64, 0]); }
                b'C' => { self.plain(number, [object, field, value as u16 as u64, 0]); }
                b'S' => { self.plain(number, [object, field, value as i16 as u64, 0]); }
                _ => { self.plain(number, [object, field, value, 0]); }
            }
        }
    }

    /// The one that Java gave a native method.
    pub fn from_address(address: u64) -> Self { Self(ptr::with_exposed_provenance(address as usize)) }
    pub fn vm(self) -> Vm {
        let mut vm = Vm(ptr::null());
        // SAFETY: There is room for the answer.
        unsafe { self.plain(GET_VM, [ptr::from_mut(&mut vm).expose_provenance() as u64, 0, 0, 0]); }
        vm
    }
    /// A reference for all threads that is never given back.
    pub fn keep(self, object: Object) -> Object {
        const NEW_GLOBAL: usize = 21;
        // SAFETY: It takes any reference.
        Object(unsafe { self.plain(NEW_GLOBAL, [object.0, 0, 0, 0]) })
    }
    pub fn find_class(self, name: &CStr) -> Object {
        // SAFETY: It takes a name.
        Object(unsafe { self.plain(FIND_CLASS, [address(name), 0, 0, 0]) })
    }
    pub fn static_method(self, class: Object, name: &CStr, signature: &CStr) -> u64 {
        // SAFETY: It takes a class and two texts.
        let found = unsafe { self.plain(GET_STATIC_METHOD, [class.0, address(name), address(signature), 0]) };
        if found == 0 { super::give_up("Java's side is of another version"); }
        found
    }
    /// Call a static method that takes one object and gives one.
    pub fn call_with(self, class: Object, method: u64, argument: Object) -> Object {
        // SAFETY: The methods that are used with this are so.
        Object(unsafe { self.plain(CALL_STATIC + 2, [class.0, method, ptr::from_ref(&argument).expose_provenance() as u64, 0]) })
    }
    /// Call a static method that takes and gives nothing.
    pub fn call_plain(self, class: Object, method: u64) {
        // SAFETY: As above.
        unsafe { self.plain(CALL_STATIC + 3 * (TYPES.len() - 1) + 2, [class.0, method, 0, 0]); }
    }
    pub fn delete(self, object: Object) {
        const DELETE_LOCAL: usize = 23;
        // SAFETY: It takes a reference of this thread.
        unsafe { self.plain(DELETE_LOCAL, [object.0, 0, 0, 0]); }
    }
}
pub fn address(text: &CStr) -> u64 { text.as_ptr().expose_provenance() as u64 }

impl Vm {
    fn function(self, number: usize) -> usize {
        // SAFETY: Java gave this, with a table of eight functions.
        unsafe { (*self.0).add(number).read() }
    }
    /// Make this thread one of Java's, which Java does not wait for at its end.
    pub fn attach(self, name: &CStr) -> Option<Env> {
        #[repr(C)]
        struct Wanted { version: i32, name: *const std::ffi::c_char, group: *const c_void }
        let wanted = Wanted { version: 0x0001_0006, name: if name.is_empty() { ptr::null() } else { name.as_ptr() }, group: ptr::null() };
        let mut env = Env(ptr::null());
        // SAFETY: This is what the function takes.
        let attach = unsafe { transmute::<usize, extern "system" fn(Vm, *mut Env, *const Wanted) -> i32>(self.function(7)) };
        (attach(self, &mut env, &wanted) == 0).then_some(env)
    }
    pub fn detach(self) {
        // SAFETY: As above.
        let detach = unsafe { transmute::<usize, extern "system" fn(Vm) -> i32>(self.function(5)) };
        detach(self);
    }
}
