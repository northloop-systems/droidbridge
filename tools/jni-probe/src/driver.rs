#![no_std]

use core::ptr::null;
use ddb_jni::{IntProbeMethod, JniEnv, NativeInterfacePrefix, JNI_VERSION_1_6};

#[repr(C)]
struct ProbeEnvironment {
    env: JniEnv,
    version: i32,
    version_calls: u32,
}

unsafe extern "C" fn get_version(env: *mut JniEnv) -> i32 {
    // The fixture creates and owns this enclosing allocation for the whole synchronous call.
    let Some(state) = env.cast::<ProbeEnvironment>().as_mut() else {
        return 0;
    };
    state.version_calls = state.version_calls.saturating_add(1);
    state.version
}

/// A fixture-only driver. The high 32 bits witness guest->driver callbacks,
/// and the low 32 bits contain the method's signed result.
#[no_mangle]
pub unsafe extern "C" fn ddb_bridge_invoke(method: IntProbeMethod, value: i32, mode: u32) -> u64 {
    let interface = NativeInterfacePrefix {
        reserved: [null(); 4],
        get_version: if mode == 2 { None } else { Some(get_version) },
    };
    let mut env = ProbeEnvironment {
        env: JniEnv {
            functions: &interface,
        },
        version: if mode == 1 { 0x0001_0004 } else { JNI_VERSION_1_6 },
        version_calls: 0,
    };
    let mut opaque_class_token: u8 = 0;
    let mut class = core::ptr::addr_of_mut!(opaque_class_token).cast();
    if mode == 3 {
        class = core::ptr::null_mut();
    }
    // Derive the raw pointer from the entire allocation, not a narrower
    // reference to the first field; the callback reads the enclosing state.
    let env_ptr = core::ptr::addr_of_mut!(env).cast::<JniEnv>();
    let result = method(env_ptr, class, value);
    (u64::from(env.version_calls) << 32) | u64::from(result as u32)
}
