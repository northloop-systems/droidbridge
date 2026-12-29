//! Java's functions, made safe: an object is never null and lives no longer than the
//! native call it belongs to, its class is checked before it is used as something, and
//! nothing goes on after an exception. All of this gives `None` when it does not work.
use super::{abi, g, Env, Handle};
use std::{ffi::{CStr, CString}, marker::PhantomData, ops::Deref, ptr::{self, NonNull}, slice};

/// What a native method may use while it runs.
#[derive(Clone, Copy)]
pub(crate) struct Jni<'j> { env: NonNull<Env>, table: &'j abi::Native }
/// An object that Java keeps until the native method returns.
pub(crate) struct Object<'j>(NonNull<std::ffi::c_void>, PhantomData<&'j ()>);
/// One that is let go before that.
pub(crate) struct Local<'j> { jni: Jni<'j>, object: Object<'j> }
/// A class that Java keeps until it is forgotten.
pub(crate) struct Class(Object<'static>);
/// A text as Java has it, and in Java's kind of UTF-8.
pub(crate) type Text = (Vec<u16>, Vec<u8>);

impl Object<'_> { pub fn handle(&self) -> Handle { self.0.as_ptr() } }
impl<'j> Deref for Local<'j> { type Target = Object<'j>; fn deref(&self) -> &Object<'j> { &self.object } }
impl Deref for Class { type Target = Object<'static>; fn deref(&self) -> &Object<'static> { &self.0 } }
impl Drop for Local<'_> {
    fn drop(&mut self) {
        if let Some(delete) = self.jni.table.delete_local_ref {
            // SAFETY: The reference is ours, and Java allows this even after an exception.
            unsafe { delete(self.jni.env.as_ptr(), self.object.handle()) };
        }
    }
}

/// Calls a function of Java. Each caller has checked that the objects are of the kind that it needs.
macro_rules! java {
    ($jni:expr, $name:ident $(, $argument:expr)*) => {{
        let function = $jni.table.$name?;
        // SAFETY: The environment works on this thread, the objects are alive, and
        // the pointers are to memory of the size that is given or end with a zero.
        let result = unsafe { function($jni.env.as_ptr(), $($argument),*) };
        $jni.quiet().then_some(result)?
    }};
}

impl<'j> Jni<'j> {
    /// # Safety
    /// The environment must be the one of the native method that runs, for all of `'j`.
    pub unsafe fn new(env: *mut Env) -> Option<Self> {
        let jni = Self { env: NonNull::new(env)?, table: abi::table(env)? };
        jni.quiet().then_some(jni)
    }
    /// # Safety
    /// It must be null or a reference that Java gave to the native method that runs.
    pub unsafe fn object(self, handle: Handle) -> Option<Object<'j>> { Some(Object(NonNull::new(handle)?, PhantomData)) }
    fn local(self, handle: Handle) -> Option<Local<'j>> { Some(Local { jni: self, object: Object(NonNull::new(handle)?, PhantomData) }) }
    fn quiet(self) -> bool {
        // SAFETY: The environment works on this thread.
        self.table.exception_check.is_some_and(|check| unsafe { check(self.env.as_ptr()) } == 0)
    }

    pub fn same(self, one: &Object, other: &Object) -> Option<bool> { Some(java!(self, is_same_object, one.handle(), other.handle()) != 0) }
    pub fn class_of(self, object: &Object) -> Option<Object<'j>> { Some(Object(NonNull::new(java!(self, get_object_class, object.handle()))?, PhantomData)) }
    /// If the object is of exactly this class.
    pub fn is_of(self, object: &Object, class: &Object) -> Option<bool> {
        let actual = self.local(java!(self, get_object_class, object.handle()))?;
        self.same(&actual, class)
    }
    fn class(self, name: &CStr) -> Option<Local<'j>> { self.local(java!(self, find_class, name.as_ptr())) }
    fn must_be(self, object: &Object, name: &CStr) -> Option<Local<'j>> {
        let class = self.class(name)?;
        self.is_of(object, &class)?.then_some(class)
    }
    fn must_fit(self, object: &Object, name: &CStr) -> Option<()> {
        let class = self.class(name)?;
        (java!(self, is_instance_of, object.handle(), class.handle()) != 0).then_some(())
    }

    /// What `long method()` of this class says.
    pub fn number(self, object: &Object, class: &CStr, method: &CStr) -> Option<i64> {
        let class = self.must_be(object, class)?;
        let method = NonNull::new(java!(self, get_method_id, class.handle(), method.as_ptr(), c"()J".as_ptr()))?;
        Some(java!(self, call_long_method_a, object.handle(), method.as_ptr(), ptr::null()))
    }
    /// If `static boolean method(type)` of this class agrees with the object.
    pub fn agrees(self, class: &CStr, method: &CStr, of: &CStr, object: &Object) -> Option<bool> {
        self.must_fit(object, of)?;
        let class = self.class(class)?;
        let signature = CString::new([b"(L", of.to_bytes(), b";)Z"].concat()).ok()?;
        let method = NonNull::new(java!(self, get_static_method_id, class.handle(), method.as_ptr(), signature.as_ptr()))?;
        let argument = object.handle();
        Some(java!(self, call_static_boolean_method_a, class.handle(), method.as_ptr(), ptr::from_ref(&argument).cast()) != 0)
    }

    /// The UTF-8 of a text of at most so many bytes.
    pub fn utf8(self, text: &Object, most: usize) -> Option<Vec<u8>> {
        self.must_be(text, c"java/lang/String")?;
        let length = usize::try_from(java!(self, get_string_utf_length, text.handle())).ok().filter(|&length| length <= most)?;
        let release = self.table.release_string_utf_chars?;
        let bytes = java!(self, get_string_utf_chars, text.handle(), ptr::null_mut());
        if bytes.is_null() { return None; }
        // SAFETY: Java lends so many bytes until they are given back.
        let copy = unsafe {
            let copy = slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec();
            release(self.env.as_ptr(), text.handle(), bytes);
            copy
        };
        (self.quiet() && !copy.contains(&0)).then_some(copy)
    }
    pub fn text(self, text: &Object) -> Option<Text> {
        self.must_be(text, c"java/lang/String")?;
        let length = usize::try_from(java!(self, get_string_length, text.handle())).ok().filter(|&length| length <= g::MAX_UTF16)?;
        let release = self.table.release_string_chars?;
        let units = java!(self, get_string_chars, text.handle(), ptr::null_mut());
        if units.is_null() { return None; }
        // SAFETY: Java lends so many units until they are given back.
        let copy = unsafe {
            let copy = slice::from_raw_parts(units, length).to_vec();
            release(self.env.as_ptr(), text.handle(), units);
            copy
        };
        Some((copy, self.utf8(text, g::MAX_UTF8)?))
    }
    /// A new text, made from one of the two forms. Both must be right.
    pub fn new_text(self, text: &Text, from_utf8: bool) -> Option<Object<'j>> {
        let handle = if from_utf8 {
            let bytes = CString::new(&*text.1).ok()?;
            java!(self, new_string_utf, bytes.as_ptr())
        } else {
            java!(self, new_string, text.0.as_ptr(), i32::try_from(text.0.len()).ok()?)
        };
        let new = Object(NonNull::new(handle)?, PhantomData);
        (self.text(&new)? == *text).then_some(new)
    }

    /// The length of an array of objects.
    pub fn count(self, array: &Object) -> Option<i32> {
        self.must_fit(array, c"[Ljava/lang/Object;")?;
        Some(java!(self, get_array_length, array.handle()))
    }
    /// One of its objects, which may be null.
    pub fn element(self, array: &Object, index: i32) -> Option<Option<Object<'j>>> {
        if !(0..self.count(array)?).contains(&index) { return None; }
        Some(NonNull::new(java!(self, get_object_array_element, array.handle(), index)).map(|handle| Object(handle, PhantomData)))
    }

    /// The numbers of a `byte[]` or `int[]`.
    pub fn numbers(self, array: &Object, kind: usize) -> Option<Vec<i32>> {
        self.must_be(array, array_class(kind)?)?;
        let length = java!(self, get_array_length, array.handle());
        let count = usize::try_from(length).ok()?;
        g::array_hex_len(kind, count)?;
        if kind == g::REF_BYTE_ARRAY {
            let mut bytes = vec![0; count];
            java!(self, get_byte_array_region, array.handle(), 0, length, bytes.as_mut_ptr());
            return Some(bytes.into_iter().map(i32::from).collect());
        }
        let mut numbers = vec![0; count];
        java!(self, get_int_array_region, array.handle(), 0, length, numbers.as_mut_ptr());
        Some(numbers)
    }
    /// Replaces all numbers of an array.
    pub fn set_numbers(self, array: &Object, kind: usize, numbers: &[i32]) -> Option<()> {
        self.must_be(array, array_class(kind)?)?;
        let length = java!(self, get_array_length, array.handle());
        if usize::try_from(length) != Ok(numbers.len()) { return None; }
        if kind == g::REF_BYTE_ARRAY {
            let bytes = numbers.iter().map(|&number| i8::try_from(number).ok()).collect::<Option<Vec<_>>>()?;
            java!(self, set_byte_array_region, array.handle(), 0, length, bytes.as_ptr());
        } else {
            java!(self, set_int_array_region, array.handle(), 0, length, numbers.as_ptr());
        }
        Some(())
    }
    pub fn new_numbers(self, kind: usize, numbers: &[i32]) -> Option<Object<'j>> {
        let length = i32::try_from(numbers.len()).ok()?;
        let handle = if kind == g::REF_BYTE_ARRAY { java!(self, new_byte_array, length) } else { java!(self, new_int_array, length) };
        let new = Object(NonNull::new(handle)?, PhantomData);
        self.set_numbers(&new, kind, numbers)?;
        Some(new)
    }

    /// Keeps a class.
    pub fn keep(self, class: &Object) -> Option<Class> {
        self.must_be(class, c"java/lang/Class")?;
        Some(Class(Object(NonNull::new(java!(self, new_global_ref, class.handle()))?, PhantomData)))
    }
    pub fn forget(self, class: Class) -> Option<()> {
        java!(self, delete_global_ref, class.handle());
        Some(())
    }
    /// Binds native methods: their names, signatures and functions.
    ///
    /// # Safety
    /// Each function must have the types that its signature says.
    pub unsafe fn register(self, class: &Class, methods: &[(&CStr, CString, Handle)]) -> Option<()> {
        let methods: Vec<_> = methods.iter().map(|(name, signature, function)| abi::NativeMethod { name: name.as_ptr(), signature: signature.as_ptr(), function: *function }).collect();
        (java!(self, register_natives, class.handle(), methods.as_ptr(), i32::try_from(methods.len()).ok()?) == 0).then_some(())
    }
    pub fn unregister(self, class: &Class) -> Option<()> { (java!(self, unregister_natives, class.handle()) == 0).then_some(()) }
}

fn array_class(kind: usize) -> Option<&'static CStr> {
    match kind { g::REF_BYTE_ARRAY => Some(c"[B"), g::REF_INT_ARRAY => Some(c"[I"), _ => None }
}
