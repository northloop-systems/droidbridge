#![no_std]
use core::{ptr,sync::atomic::{AtomicUsize, Ordering}, ffi::c_void};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};
static SAVED: AtomicUsize = AtomicUsize::new(0);

#[repr(C)]
union JValue { int: i32, wide: i64 }
fn argument(v:i32)->JValue { JValue{wide:i64::from(v)} }

unsafe extern "system" fn round(env:*mut Env,receiver:Handle,value:i32)->i32{
    let Some(table)=abi::table(env) else{return -99;};
    let (Some(class),Some(get),Some(call),Some(void),Some(delete))=(table.get_object_class,table.get_method_id,
        table.call_int_method_a,table.call_void_method_a,table.delete_local_ref) else{return -99;};
    let owner=class(env,receiver);
    if owner.is_null(){return -1;}
    let read=get(env,owner,c"readState".as_ptr(),c"()I".as_ptr());
    let set=get(env,owner,c"setState".as_ptr(),c"(I)V".as_ptr());
    let mix=get(env,owner,c"mix".as_ptr(),c"(I)I".as_ptr());
    let bump=get(env,owner,c"bump".as_ptr(),c"()V".as_ptr());
    if [read,set,mix,bump].iter().any(|p|p.is_null()){return -2;}
    let before=call(env,receiver,read,ptr::null());
    let arg=argument(value);
    void(env,receiver,set,(&arg as *const JValue).cast::<c_void>());
    if call(env,receiver,read,ptr::null())!=value{return -3;}
    let arg=argument(before);
    let combined=call(env,receiver,mix,(&arg as *const JValue).cast::<c_void>());
    if combined!=value^before{return -4;}
    void(env,receiver,bump,ptr::null());
    let result=call(env,receiver,read,ptr::null());
    if result!=combined.wrapping_add(1){return -5;}
    SAVED.store(read.addr(),Ordering::Relaxed);
    delete(env,owner);
    result
}
unsafe extern "system" fn refuse(env:*mut Env, receiver:Handle, case_id:i32)->i32{
    let Some(table)=abi::table(env) else{return -99;};
    let (Some(class),Some(get),Some(call),Some(delete))=(table.get_object_class,table.get_method_id,
        table.call_int_method_a,table.delete_local_ref) else{return -99;};
    let owner=class(env,receiver);
    if owner.is_null(){return -1;}
    if case_id==4 {delete(env,owner);return get(env,owner,c"readState".as_ptr(),c"()I".as_ptr()).is_null() as i32;}
    if case_id==5 { return call(env,receiver,ptr::without_provenance_mut(SAVED.load(Ordering::Relaxed)),ptr::null()); }
    let (name,desc)=match case_id{
        1=>(c"missing",c"()I"),
        2=>(c"staticValue",c"()I"),
        3=>(c"readState",c"()J"),
        6=>(c"throwValue",c"()I"),
        7=>(c"reenter",c"()I"),
        8=>(c"hidden",c"()I"),
        9=>(c"hashCode",c"()I"),
        10=>(c"readState",c"()I"),
        _=>return -99
    };
    let method=get(env,owner,name.as_ptr(),desc.as_ptr());
    if method.is_null(){return -2;}
    if case_id==10{return call(env,ptr::null_mut(),method,ptr::null());}
    call(env,receiver,method,ptr::null())
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32{
    let Some(env)=abi::env_for(vm) else{return -1;};
    let Some(table)=abi::table(env) else{return -1;};
    let (Some(find),Some(register))=(table.find_class,table.register_natives) else{return -1;};
    let owner=find(env,c"dev/ddb/external/CallbackBridge".as_ptr());
    if owner.is_null(){return -1;}
    let methods=[
        NativeMethod{name:c"round".as_ptr(),signature:c"(I)I".as_ptr(),function:round as Handle},
        NativeMethod{name:c"refuse".as_ptr(),signature:c"(I)I".as_ptr(),function:refuse as Handle},
    ];
    if register(env,owner,methods.as_ptr(),methods.len() as i32)==0{abi::VERSION}else{-1}
}
