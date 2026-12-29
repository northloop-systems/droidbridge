//! Lists of Java methods and fields that the bridge answers. The address of an
//! entry is the ID that the app gets.
use super::{super::equals, Handle};
use core::{ffi::{c_char, CStr}, ptr};

pub(super) struct Method<T: 'static> { name: &'static CStr, /** `None` if any will do. */ signature: Option<&'static CStr>, does: T }
pub(super) const fn method<T>(name: &'static CStr, signature: &'static CStr, does: T) -> Method<T> { Method { name, signature: Some(signature), does } }
pub(super) const fn any<T>(name: &'static CStr, does: T) -> Method<T> { Method { name, signature: None, does } }

impl<T: Copy> Method<T> { pub(super) fn does(&self) -> T { self.does } }

pub(super) unsafe fn find<T>(list: &'static [Method<T>], name: *const c_char, signature: *const c_char) -> Option<Handle> {
    list.iter().find(|m| equals(name, m.name) && m.signature.is_none_or(|s| equals(signature, s))).map(|m| ptr::from_ref(m) as Handle)
}
/// What an ID means, if it is of this list.
pub(super) fn get<T: Copy>(list: &'static [Method<T>], id: Handle) -> Option<T> {
    list.iter().find(|m| ptr::from_ref(*m) as Handle == id).map(|m| m.does)
}
