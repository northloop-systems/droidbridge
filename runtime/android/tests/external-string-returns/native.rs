#![no_std]
use core::{ptr, slice, sync::atomic::{AtomicU32, AtomicUsize, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

static COVER: AtomicU32 = AtomicU32::new(0);
static PRIOR: AtomicUsize = AtomicUsize::new(0);
const VALUE: [u16; 5] = [0x41, 0, 0xd83d, 0xde03, 0x5a];
const MUTF: [u8; 11] = [0x41,0xc0,0x80,0xed,0xa0,0xbd,0xed,0xb8,0x83,0x5a,0];
fn mark(bit: u32) { COVER.fetch_or(bit, Ordering::Relaxed); }

unsafe fn matches(env: *mut Env, value: Handle, expected: &[u16]) -> bool {
    if value.is_null() { return false; }
    let Some(t) = abi::table(env) else { return false; };
    let (Some(length), Some(chars), Some(release)) = (t.get_string_length, t.get_string_chars, t.release_string_chars)
        else { return false; };
    if length(env, value) != expected.len() as i32 { return false; }
    let mut copied=0;
    let data=chars(env,value,&mut copied);
    if data.is_null() { return false; }
    let equal = copied == 1 && slice::from_raw_parts(data,expected.len()) == expected;
    release(env,value,data);
    equal
}
unsafe fn exact(env: *mut Env, value: Handle) -> bool {
    if !matches(env,value,&VALUE) { return false; }
    let Some(t)=abi::table(env) else { return false; };
    let (Some(length),Some(chars),Some(release))=(t.get_string_utf_length,t.get_string_utf_chars,t.release_string_utf_chars)
        else { return false; };
    let mut copied=0;
    if length(env,value) != 10 { return false; }
    let data=chars(env,value,&mut copied);
    if data.is_null() { return false; }
    let equal=copied==1 && slice::from_raw_parts(data.cast::<u8>(),11)==MUTF;
    release(env,value,data);
    equal
}
unsafe extern "system" fn create16(env:*mut Env,_:Handle)->Handle {
    let Some(t)=abi::table(env) else { return ptr::null_mut(); };
    let Some(new)=t.new_string else { return ptr::null_mut(); };
    let value=new(env,VALUE.as_ptr(),VALUE.len() as i32);
    if !exact(env,value) { return ptr::null_mut(); }
    mark(1);
    PRIOR.store(value.addr(),Ordering::Relaxed);
    value
}
unsafe extern "system" fn create8(env:*mut Env,_:Handle)->Handle {
    let Some(t)=abi::table(env) else { return ptr::null_mut(); };
    let Some(new)=t.new_string_utf else { return ptr::null_mut(); };
    let value=new(env,MUTF.as_ptr().cast());
    if !exact(env,value) { return ptr::null_mut(); }
    mark(2);
    value
}
unsafe extern "system" fn transfer(env:*mut Env,_:Handle,value:Handle)->Handle {
    if value.is_null() { mark(8);return value; }
    if exact(env,value) { mark(4); return value; }
    let Some(t)=abi::table(env) else { return ptr::null_mut(); };
    let Some(new)=t.new_string_utf else { return ptr::null_mut(); };
    if matches(env,value,&[0x6e,0x65,0x77]) {
        let result=new(env,MUTF.as_ptr().cast());
        if exact(env,result) { mark(16); return result; }
    }
    if matches(env,value,&[0x69,0x6e,0x76,0x61,0x6c,0x69,0x64]) {
        // Standard four-byte UTF-8 encoding is invalid modified UTF-8.
        return new(env,[0xf0u8,0x9f,0x98,0x83,0].as_ptr().cast());
    }
    if matches(env,value,&[0x77,0x72,0x6f,0x6e,0x67]) {
        if let Some(class)=t.get_object_class { return class(env,value); }
    }
    if matches(env,value,&[0x73,0x74,0x61,0x6c,0x65]) {
        return ptr::without_provenance_mut(PRIOR.load(Ordering::Relaxed));
    }
    ptr::null_mut()
}
unsafe extern "system" fn matches_expected(env: *mut Env, _: Handle, value: Handle) -> u8 {
    u8::from(!value.is_null() && exact(env, value))
}
unsafe extern "system" fn state(_: *mut Env,_:Handle)->i64 { COVER.load(Ordering::Relaxed) as i64 }
#[cfg(dynamic_helper)]
unsafe extern "system" fn color(_: *mut Env, _: Handle, input: i64) -> i64 {
    extern "C" {
        fn dlopen(name: *const core::ffi::c_char, flags: i32) -> Handle;
        fn dlsym(handle: Handle, name: *const core::ffi::c_char) -> Handle;
    }
    if COVER.load(Ordering::Relaxed) != 31 { return -1; }
    let library = dlopen(c"libexternal_color.so".as_ptr(), 2);
    if library.is_null() { return -1; }
    let transform = dlsym(library, c"external_color_transform".as_ptr());
    if transform.is_null() { return -1; }
    let apply: unsafe extern "C" fn(i32, i32, i32) -> i32 = core::mem::transmute(transform);
    (input & !0x00ff_ffff) | i64::from(apply(input as i32, 1, 2))
}
#[cfg(not(dynamic_helper))]
unsafe extern "system" fn color(_: *mut Env,_:Handle,input:i64)->i64 {
    if COVER.load(Ordering::Relaxed) != 31 { -1 } else { input ^ 0x010203 }
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32 {
    let Some(env)=abi::env_for(vm) else { return -1; };
    let Some(t)=abi::table(env) else { return -1; };
    let (Some(find),Some(register))=(t.find_class,t.register_natives) else { return -1; };
    let owner=find(env,c"dev/ddb/external/StringBridge".as_ptr());
    if owner.is_null(){return -1;}
    let methods=[
        NativeMethod{name:c"matchesExpected".as_ptr(),signature:c"(Ljava/lang/String;)Z".as_ptr(),function:matches_expected as Handle},
        NativeMethod{name:c"createUtf16".as_ptr(),signature:c"()Ljava/lang/String;".as_ptr(),function:create16 as Handle},
        NativeMethod{name:c"createModifiedUtf8".as_ptr(),signature:c"()Ljava/lang/String;".as_ptr(),function:create8 as Handle},
        NativeMethod{name:c"transfer".as_ptr(),signature:c"(Ljava/lang/String;)Ljava/lang/String;".as_ptr(),function:transfer as Handle},
        NativeMethod{name:c"state".as_ptr(),signature:c"()J".as_ptr(),function:state as Handle},
        NativeMethod{name:c"color".as_ptr(),signature:c"(J)J".as_ptr(),function:color as Handle},
    ];
    if register(env,owner,methods.as_ptr(),methods.len() as i32)==0{abi::VERSION}else{-1}
}
