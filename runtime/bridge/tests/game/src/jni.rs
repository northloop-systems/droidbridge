//! Calls the bridge as a game built for ARM64 does.
use ddb_fixture_jni::{Env, Handle, NativeMethod};
use std::{ffi::{c_char, CStr, CString}, ptr::null_mut};

/// The arguments of a variadic call, laid out as on ARM64: five in registers
/// after the three that every call has, the others on the stack.
#[repr(C)]
struct Va { stack: *const i64, top: *const i64, floats: *const i64, offset: i32, float_offset: i32 }

#[derive(Clone, Copy)]
pub struct Jni(pub *mut Env);
/// Numbers of the functions in the JNI specification.
pub mod number {
    pub const NEW_OBJECT_V: usize = 29;
    pub const OBJECT_V: usize = 35;
    pub const OBJECT_A: usize = 36;
    pub const INT_V: usize = 50;
    pub const LONG_V: usize = 53;
    pub const FLOAT_V: usize = 56;
    pub const VOID_V: usize = 62;
    pub const STATIC_OBJECT_V: usize = 115;
    pub const STATIC_BOOLEAN_V: usize = 118;
}

impl Jni {
    pub fn function(self, number: usize) -> Handle {
        // SAFETY: The table has 233 entries, all as large as a pointer.
        unsafe { (*self.0).slots.cast::<Handle>().add(number).read() }
    }
    pub fn call<R>(self, number: usize, object: Handle, method: Handle, args: &[i64]) -> R {
        let mut registers = [0i64; 5];
        let (few, rest) = args.split_at(args.len().min(5));
        registers[5 - few.len()..].copy_from_slice(few);
        let mut list = Va { stack: rest.as_ptr(), top: registers.as_ptr_range().end, floats: registers.as_ptr(), offset: -8 * few.len() as i32, float_offset: 0 };
        // SAFETY: All functions with a list of arguments have this type.
        unsafe { std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, *mut Va) -> R>(self.function(number))(self.0, object, method, &mut list) }
    }
    /// The same call with an array of arguments.
    pub fn call_array(self, object: Handle, method: Handle, args: &[i64]) -> Handle {
        // SAFETY: As above, but for CallObjectMethodA.
        unsafe { std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, Handle, *const i64) -> Handle>(self.function(number::OBJECT_A))(self.0, object, method, args.as_ptr()) }
    }
    pub fn class(self, name: &str) -> Handle {
        let name = CString::new(name).unwrap();
        // SAFETY: The name lives through the call.
        unsafe { (*(*self.0).slots).find_class.unwrap()(self.0, name.as_ptr()) }
    }
    fn member(self, number: usize, class: Handle, name: &str, signature: &str) -> Handle {
        let (name, signature) = (CString::new(name).unwrap(), CString::new(signature).unwrap());
        // SAFETY: GetMethodID, GetStaticMethodID and the two for fields have this type.
        unsafe { std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, *const c_char, *const c_char) -> Handle>(self.function(number))(self.0, class, name.as_ptr(), signature.as_ptr()) }
    }
    pub fn method(self, class: Handle, name: &str, signature: &str) -> Handle { self.member(33, class, name, signature) }
    pub fn static_method(self, class: Handle, name: &str, signature: &str) -> Handle { self.member(113, class, name, signature) }
    /// Look up a method and call it.
    pub fn ask<R>(self, number: usize, object: Handle, class: &str, name: &str, signature: &str, args: &[i64]) -> R {
        let method = self.method(self.class(class), name, signature);
        assert!(!method.is_null(), "no {class}.{name}{signature}");
        self.call(number, object, method, args)
    }

    pub fn string(self, text: &[u16]) -> Handle {
        // SAFETY: The text lives through the call.
        unsafe { (*(*self.0).slots).new_string.unwrap()(self.0, text.as_ptr(), text.len() as i32) }
    }
    pub fn string_utf(self, text: &CStr) -> Handle {
        // SAFETY: The text lives through the call.
        unsafe { (*(*self.0).slots).new_string_utf.unwrap()(self.0, text.as_ptr()) }
    }
    /// What GetStringUTFChars gives.
    pub fn bytes(self, string: Handle) -> Vec<u8> {
        // SAFETY: The bridge's text ends with a zero, and is given back after the copy.
        unsafe {
            let table = &*(*self.0).slots;
            let text = table.get_string_utf_chars.unwrap()(self.0, string, null_mut());
            assert!(!text.is_null());
            let copy = CStr::from_ptr(text).to_bytes().to_vec();
            assert_eq!(table.get_string_utf_length.unwrap()(self.0, string), copy.len() as i32);
            table.release_string_utf_chars.unwrap()(self.0, string, text);
            copy
        }
    }
    pub fn text(self, string: Handle) -> String { String::from_utf8(self.bytes(string)).unwrap() }
    /// What GetStringChars gives.
    pub fn units(self, string: Handle) -> Vec<u16> {
        // SAFETY: The bridge's text has as many units as it says, and is given back after the copy.
        unsafe {
            let table = &*(*self.0).slots;
            let text = table.get_string_chars.unwrap()(self.0, string, null_mut());
            assert!(!text.is_null());
            let copy = std::slice::from_raw_parts(text, table.get_string_length.unwrap()(self.0, string) as usize).to_vec();
            table.release_string_chars.unwrap()(self.0, string, text);
            copy
        }
    }

    /// A new byte[], filled through GetByteArrayElements.
    pub fn array(self, data: &[u8]) -> Handle {
        // SAFETY: The elements are as many as asked for, and are given back after writing them.
        unsafe {
            let array = (*(*self.0).slots).new_byte_array.unwrap()(self.0, data.len() as i32);
            if array.is_null() { return array; }
            let elements = std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, *mut u8) -> *mut u8>(self.function(184))(self.0, array, null_mut());
            assert!(!elements.is_null());
            elements.copy_from_nonoverlapping(data.as_ptr(), data.len());
            std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle, *mut u8, i32)>(self.function(192))(self.0, array, elements, 0);
            array
        }
    }
    pub fn length(self, array: Handle) -> i32 {
        // SAFETY: The bridge checks the array.
        unsafe { (*(*self.0).slots).get_array_length.unwrap()(self.0, array) }
    }
    pub fn change(self, array: Handle, from: i32, data: &[u8]) {
        // SAFETY: The data lives through the call.
        unsafe { (*(*self.0).slots).set_byte_array_region.unwrap()(self.0, array, from, data.len() as i32, data.as_ptr().cast()); }
    }
    pub fn data(self, array: Handle) -> Vec<u8> {
        let mut data = vec![0; self.length(array) as usize];
        // SAFETY: There is room for the whole array.
        unsafe { (*(*self.0).slots).get_byte_array_region.unwrap()(self.0, array, 0, data.len() as i32, data.as_mut_ptr().cast()); }
        data
    }
    pub fn element(self, array: Handle, index: i32) -> Handle {
        // SAFETY: The bridge checks the array and the index.
        unsafe { (*(*self.0).slots).get_object_array_element.unwrap()(self.0, array, index) }
    }
    pub fn objects(self, length: i32, class: &str) -> Handle {
        let class = self.class(class);
        // SAFETY: This is the type of NewObjectArray.
        unsafe { std::mem::transmute::<Handle, unsafe extern "system" fn(*mut Env, i32, Handle, Handle) -> Handle>(self.function(172))(self.0, length, class, null_mut()) }
    }
    pub fn forget(self, reference: Handle) {
        // SAFETY: The bridge checks the reference.
        unsafe { (*(*self.0).slots).delete_local_ref.unwrap()(self.0, reference) }
    }
    pub fn class_of(self, object: Handle) -> Handle {
        // SAFETY: The bridge checks the object.
        unsafe { (*(*self.0).slots).get_object_class.unwrap()(self.0, object) }
    }
    pub fn same(self, a: Handle, b: Handle) -> bool {
        // SAFETY: The bridge checks both.
        unsafe { (*(*self.0).slots).is_same_object.unwrap()(self.0, a, b) != 0 }
    }
    pub fn is(self, object: Handle, class: &str) -> bool {
        let class = self.class(class);
        // SAFETY: The bridge checks both.
        unsafe { (*(*self.0).slots).is_instance_of.unwrap()(self.0, object, class) != 0 }
    }
    pub fn failing(self) -> bool {
        // SAFETY: There is nothing to get wrong.
        unsafe { (*(*self.0).slots).exception_check.unwrap()(self.0) != 0 }
    }
    pub fn register(self, class: &str, methods: &[(&CStr, &CStr, Handle)]) -> i32 {
        let class = self.class(class);
        let methods: Vec<_> = methods.iter().map(|(name, signature, function)| NativeMethod { name: name.as_ptr(), signature: signature.as_ptr(), function: *function }).collect();
        // SAFETY: The names live through the call, and the functions as long as the game.
        unsafe { (*(*self.0).slots).register_natives.unwrap()(self.0, class, methods.as_ptr(), methods.len() as i32) }
    }
}

