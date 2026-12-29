//! The functions that Java calls for native methods: one for each number of a method and
//! each shape, as a function cannot find out in another way which method it stands for.
use super::{call, g, Env, Handle, Outcome};

/// What Java passes to a native method.
#[derive(Clone, Copy)]
pub(super) enum Argument { Number(i64), Object(Handle) }
impl From<u8> for Argument { fn from(value: u8) -> Self { Self::Number(value.into()) } }
impl From<i32> for Argument { fn from(value: i32) -> Self { Self::Number(value.into()) } }
impl From<i64> for Argument { fn from(value: i64) -> Self { Self::Number(value) } }
impl From<Handle> for Argument { fn from(value: Handle) -> Self { Self::Object(value) } }

/// What a native method returns. The result was checked, so it always fits.
trait Return { fn from(outcome: Outcome) -> Option<Self> where Self: Sized; }
impl Return for () { fn from(outcome: Outcome) -> Option<()> { outcome.number().map(drop) } }
impl Return for u8 { fn from(outcome: Outcome) -> Option<u8> { outcome.number()?.try_into().ok() } }
impl Return for i32 { fn from(outcome: Outcome) -> Option<i32> { outcome.number()?.try_into().ok() } }
impl Return for i64 { fn from(outcome: Outcome) -> Option<i64> { outcome.number() } }
impl Return for Handle { fn from(outcome: Outcome) -> Option<Handle> { match outcome { Outcome::Object(handle) => Some(handle), Outcome::Number(_) => None } } }

/// # Safety
/// The environment and the objects must be those that Java gave to the function.
unsafe fn answer<R: Return>(env: *mut Env, receiver: Handle, id: usize, arguments: &[Argument]) -> R {
    // There is no result that would be right after a refusal, and Java cannot go on without one.
    call(env, receiver, id, arguments).and_then(R::from).unwrap_or_else(|| {
        eprintln!("DDB native call refused: scoped JNI argument, receiver, or guest execution failed");
        std::process::abort()
    })
}

macro_rules! sixteen {
    ($entry:ident, $first:expr) => { [
        $entry::<{ $first }> as Handle, $entry::<{ $first + 1 }> as Handle, $entry::<{ $first + 2 }> as Handle, $entry::<{ $first + 3 }> as Handle,
        $entry::<{ $first + 4 }> as Handle, $entry::<{ $first + 5 }> as Handle, $entry::<{ $first + 6 }> as Handle, $entry::<{ $first + 7 }> as Handle,
        $entry::<{ $first + 8 }> as Handle, $entry::<{ $first + 9 }> as Handle, $entry::<{ $first + 10 }> as Handle, $entry::<{ $first + 11 }> as Handle,
        $entry::<{ $first + 12 }> as Handle, $entry::<{ $first + 13 }> as Handle, $entry::<{ $first + 14 }> as Handle, $entry::<{ $first + 15 }> as Handle,
    ] };
}
macro_rules! shapes {
    ($signature:expr, $id:expr; $($($number:pat_param)|+ => ($($argument:ident: $type:ty),*) $(-> $result:ty)?;)*) => {
        match $signature {
            $($($number)|+ => {
                unsafe extern "system" fn entry<const ID: usize>(env: *mut Env, receiver: Handle $(, $argument: $type)*) $(-> $result)? {
                    answer(env, receiver, ID, &[$($argument.into()),*])
                }
                // Not on the stack, as Java's threads here have a small one.
                const ALL: &[[Handle; 16]; g::MAX_METHODS / 16] = &[
                    sixteen!(entry, 0), sixteen!(entry, 16), sixteen!(entry, 32), sixteen!(entry, 48),
                    sixteen!(entry, 64), sixteen!(entry, 80), sixteen!(entry, 96), sixteen!(entry, 112),
                ];
                ALL.as_flattened().get($id).copied()
            })*
            _ => None,
        }
    };
}

/// The function for a method with this signature (a number of `g::SIGNATURES`).
pub(super) fn entry(signature: usize, id: usize) -> Option<Handle> {
    shapes! { signature, id;
        0 => ();
        1 => () -> i32;
        2 => () -> i64;
        3 => () -> u8;
        4 => (a: i32);
        5 => (a: i32) -> i32;
        6 => (a: i32) -> i64;
        7 => (a: i32) -> u8;
        8 => (a: i64);
        9 => (a: i64) -> i32;
        10 => (a: i64) -> i64;
        11 => (a: i64) -> u8;
        12 => (a: u8);
        13 => (a: u8) -> i32;
        14 => (a: u8) -> i64;
        15 => (a: u8) -> u8;
        16 | 21 | 23 | 24 | 35 | 36 | g::ASSETS_VOID | g::APP_REF_VOID => (a: Handle);
        17 => (a: i32, b: Handle, c: i64);
        18 => (a: i32, b: i32);
        19 => (a: i64, b: i64);
        20 => (a: i64, b: i64, c: u8);
        22 | 29 => (a: Handle) -> i32;
        25 | 26 | 30 => () -> Handle;
        27 | 28 | 31 => (a: Handle) -> Handle;
        32 => (a: i64, b: i64, c: i64, d: Handle);
        33 => (a: i64, b: i64, c: Handle);
        34 => (a: i32, b: Handle, c: Handle, d: i64);
        37 => (a: i32, b: Handle);
        38 => (a: i32, b: Handle) -> u8;
        39 | g::APP_REF_BOOL => (a: Handle) -> u8;
        40 => (a: i32, b: i32, c: i32, d: i32);
        41 => (a: i64, b: i64, c: i64, d: i64);
        g::REFLECTION => (a: i64, b: Handle, c: Handle, d: Handle) -> Handle;
    }
}
