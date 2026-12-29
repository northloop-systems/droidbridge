//! The arguments of a call from the app to a Java method.
use super::Handle;
use core::ffi::c_void;

/// A `va_list` of ARM64. Only part of the arguments is in memory in order.
#[repr(C)]
struct List { stack: *const i64, top: *const u8, floats: *const u8, offset: i32, float_offset: i32 }

#[derive(Clone, Copy)]
pub(super) enum Args { /** A `va_list`, or null. */ List(Handle), /** An array, or null. */ Values(*const c_void) }
impl Args {
    pub const NONE: Self = Self::List(core::ptr::null_mut());
    /// Argument `n`, or 0 without arguments. No known method takes a float.
    pub(super) unsafe fn get(self, n: usize) -> i64 {
        match self {
            Args::Values(all) => if all.is_null() { 0 } else { *all.cast::<i64>().add(n) },
            Args::List(list) => {
                let Some(list) = list.cast::<List>().as_ref() else { return 0; };
                // The first ones are in saved registers, below `top`.
                let at = list.offset + 8 * n as i32;
                if list.offset >= 0 { *list.stack.add(n) }
                else if at < 0 { *list.top.offset(at as isize).cast::<i64>() }
                else { *list.stack.add((at / 8) as usize) }
            }
        }
    }
    pub(super) unsafe fn handle(self, n: usize) -> Handle { self.get(n) as Handle }
}
