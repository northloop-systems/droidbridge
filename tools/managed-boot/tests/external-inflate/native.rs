#![no_std]
use core::{ffi::{c_char,c_void},mem::size_of,ptr};
use ddb_fixture_jni::{self as abi,Env,Handle,Vm,NativeMethod};
// Explicit LP64 C ABI layout, independent of implementation's Rust struct.
#[repr(C)]
struct Stream {
    next_in:*const u8, avail_in:u32,total_in:u64,
    next_out:*mut u8, avail_out:u32,total_out:u64,
    msg:*mut c_char,state:*mut c_void,zalloc:usize,zfree:usize,
    opaque:*mut c_void,data_type:i32,adler:u64,reserved:u64,
}
extern "C" {
    fn zlibVersion()->*const c_char;
    fn inflateInit_(s:*mut Stream,version:*const c_char,len:i32)->i32;
    fn inflateInit2_(s:*mut Stream,bits:i32,version:*const c_char,len:i32)->i32;
    fn inflate(s:*mut Stream,flush:i32)->i32;
    fn inflateReset(s:*mut Stream)->i32;
    fn inflateEnd(s:*mut Stream)->i32;
}
unsafe extern "C" fn custom_alloc(_: *mut c_void, _:u32, _:u32)->*mut c_void {ptr::null_mut()}
fn stream()->Stream { unsafe { core::mem::zeroed() } }
include!("vectors.rs");
fn decode(s:&mut Stream,data:&[u8])->bool {
    let mut out=[0u8; 257];
    let mut offset=0;
    let mut produced=0;
    for _ in 0..500 {
        if s.avail_in==0 && offset<data.len() {
            let size=core::cmp::min(5,data.len()-offset);
            s.next_in=unsafe{data.as_ptr().add(offset)};
            s.avail_in=size as u32;
            offset+=size;
        }
        if produced==out.len() {return false;}
        s.next_out=unsafe{out.as_mut_ptr().add(produced)};
        let amount=core::cmp::min(7,out.len()-produced);
        s.avail_out=amount as u32;
        let ret=unsafe{inflate(s,0)};
        produced+=amount-s.avail_out as usize;
        if ret==1 {
            return s.total_out==256 && s.total_in==data.len() as u64 && produced==256
                && out[..256].iter().enumerate().all(|(i,&value)| value==((i*7+i/3)%41) as u8)
                && out[256]==0;
        }
        if ret!=0 {return false;}
    }
    false
}
unsafe extern "system" fn verify(_: *mut Env,_:Handle,input:i32)->i32 {
    for (bits,data) in [(15,WRAPPED),(-15,RAW)] {
        let mut s=stream();
        if inflateInit2_(&mut s,bits,zlibVersion(),size_of::<Stream>() as i32)!=0 {return -1;}
        let mut byte=0;
        s.next_out=&mut byte;s.avail_out=1;
        if inflate(&mut s,0)!=-5 {return -2;}
        if !decode(&mut s,data) || inflateReset(&mut s)!=0 || !decode(&mut s,data) {return -3;}
        if inflateEnd(&mut s)!=0 || inflateEnd(&mut s)!=-2 {return -4;}
    }
    let mut s=stream();
    if inflateInit2_(&mut s,15,zlibVersion(),0)!=-6 || inflateInit2_(&mut s,15,zlibVersion(),size_of::<Stream>() as i32)!=0 {return -5;}
    let bad=[0xffu8;8];let mut out=[0u8;16];
    s.next_in=bad.as_ptr();s.avail_in=8;s.next_out=out.as_mut_ptr();s.avail_out=16;
    if inflate(&mut s,0)!=-3 || inflateEnd(&mut s)!=0 {return -6;}
    let mut partial=core::mem::MaybeUninit::<Stream>::uninit();
    let p=partial.as_mut_ptr();
    ptr::addr_of_mut!((*p).next_in).write(ptr::null());
    ptr::addr_of_mut!((*p).avail_in).write(0);
    ptr::addr_of_mut!((*p).zalloc).write(0);
    ptr::addr_of_mut!((*p).zfree).write(0);
    ptr::addr_of_mut!((*p).opaque).write(ptr::null_mut());
    if inflateInit_(p,zlibVersion(),0)!=-6 || inflateEnd(p)!=-2 || inflate(p,0)!=-2 {return -12;}
    if inflateInit_(p,zlibVersion(),size_of::<Stream>() as i32)!=0 {return -12;}
    let live=&mut *p;
    let mut one=0;
    live.next_out=&mut one;
    live.avail_out=1;
    if inflate(live,99)!=-2 {return -13;}
    live.avail_out=16*1024*1024+1;
    if inflate(live,0)!=-2 {return -14;}
    live.avail_out=1;
    if !decode(live,WRAPPED) || inflateEnd(p)!=0 {return -15;}
    let mut rejected=stream();
    rejected.zalloc=custom_alloc as usize;
    if inflateInit_(&mut rejected,zlibVersion(),size_of::<Stream>() as i32)!=-2 {return -16;}
    let mut states:[Stream;17]=core::mem::zeroed();
    for i in 0..16 {
        if inflateInit2_(states.as_mut_ptr().add(i),15,zlibVersion(),size_of::<Stream>() as i32)!=0 {return -7;}
    }
    if inflateInit2_(states.as_mut_ptr().add(16),15,zlibVersion(),size_of::<Stream>() as i32)!=-4 {return -8;}
    let mut copied=core::ptr::read(states.as_ptr());
    if inflateEnd(&mut copied)!=-2 {return -9;}
    for i in 0..16 {
        if inflateEnd(states.as_mut_ptr().add(i))!=0 {return -10;}
    }
    if inflateInit2_(states.as_mut_ptr().add(16),15,zlibVersion(),size_of::<Stream>() as i32)!=0
        || inflateEnd(states.as_mut_ptr().add(16))!=0 {return -11;}
    input ^ 0x010203
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32 {
    let Some(env)=abi::env_for(vm) else{return -1;};
    let Some(table)=abi::table(env) else{return -1;};
    let (Some(find),Some(register))=(table.find_class,table.register_natives) else{return -1;};
    let class=find(env,c"dev/ddb/external/InflateActivity".as_ptr());
    if class==ptr::null_mut(){return -1;}
    let native=NativeMethod{name:c"verify".as_ptr(),signature:c"(I)I".as_ptr(),function:verify as Handle};
    if register(env,class,&native,1)==0{abi::VERSION}else{-1}
}
