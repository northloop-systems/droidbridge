#![no_std]
use core::sync::atomic::{AtomicU32,AtomicPtr,Ordering::Relaxed};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};
static COVER:AtomicU32=AtomicU32::new(0);
static SAVED:AtomicPtr<core::ffi::c_void>=AtomicPtr::new(core::ptr::null_mut());

unsafe extern "system" fn inspect(env:*mut Env,_:Handle,array:Handle)->u8 {
    if array.is_null() { COVER.fetch_or(1,Relaxed);return 1; }
    let Some(table)=abi::table(env) else{return 0;};
    let (Some(length),Some(get),Some(same),Some(class),Some(delete))=(table.get_array_length,table.get_object_array_element,table.is_same_object,table.get_object_class,table.delete_local_ref) else{return 0;};
    let len=length(env,array);
    if len==0 {COVER.fetch_or(2,Relaxed);return 1;}
    if len==16 {
        for i in 0..16 {if !get(env,array,i).is_null() {return 0;}}
        COVER.fetch_or(16,Relaxed);return 1;
    }
    if len!=4 {return 0;}
    let first=get(env,array,0);let absent=get(env,array,1);let duplicate=get(env,array,2);let other=get(env,array,3);
    let c1=class(env,first);let c2=class(env,other);let ca=class(env,array);
    if first.is_null() || duplicate.is_null() || other.is_null() || !absent.is_null()
        || same(env,first,duplicate)!=1 || same(env,first,other)!=0 || c1.is_null() || c2.is_null() || ca.is_null()
        || same(env,c1,c2)!=1 || same(env,c1,ca)!=0 {return 0;}
    delete(env,first);
    let new_first=get(env,array,0);
    if new_first.is_null() || new_first==first || same(env,new_first,duplicate)!=1 {return 0;}
    for h in [new_first,duplicate,other,c1,c2,ca] {delete(env,h);}
    // Already issued seven local handles. All remaining 25 slots must be
    // usable exactly once before the separately tested 33rd request refuses.
    for _ in 0..25 {
        let value=get(env,array,0);
        if value.is_null(){return 0;}
        delete(env,value);
    }
    COVER.fetch_or(4,Relaxed);1
}
unsafe extern "system" fn receiver_array(env:*mut Env,receiver:Handle,array:Handle)->u8 {
    let Some(table)=abi::table(env) else{return 0;};
    let (Some(length),Some(get),Some(same))=(table.get_array_length,table.get_object_array_element,table.is_same_object) else{return 0;};
    if length(env,array)!=3 {return 0;}
    let first=get(env,array,0);let second=get(env,array,1);let third=get(env,array,2);
    if same(env,receiver,first)!=1 || same(env,receiver,second)!=0 || same(env,first,third)!=1 {return 0;}
    COVER.fetch_or(8,Relaxed);1
}
unsafe extern "system" fn retain(env:*mut Env,_:Handle,array:Handle) {
    if let Some(get)=abi::table(env).and_then(|t|t.get_object_array_element){SAVED.store(get(env,array,0),Relaxed);}
}
unsafe extern "system" fn stale(env:*mut Env,_:Handle,array:Handle) {
    if let Some(table)=abi::table(env) { if let (Some(get),Some(same))=(table.get_object_array_element,table.is_same_object) {let current=get(env,array,0);let _=same(env,current,SAVED.load(Relaxed));} }
}
unsafe extern "system" fn bounds(env:*mut Env,_:Handle,array:Handle) {if let Some(get)=abi::table(env).and_then(|t|t.get_object_array_element){let _=get(env,array,4);}}
unsafe extern "system" fn deleted(env:*mut Env,_:Handle,array:Handle) {
    if let Some(table)=abi::table(env) { if let (Some(get),Some(delete),Some(same))=(table.get_object_array_element,table.delete_local_ref,table.is_same_object) {
        let a=get(env,array,0);delete(env,a);let b=get(env,array,0);let _=same(env,a,b); } }
}
unsafe extern "system" fn exhaust(env:*mut Env,_:Handle,array:Handle) {
    if let Some(table)=abi::table(env) {if let (Some(get),Some(delete))=(table.get_object_array_element,table.delete_local_ref) {
        for _ in 0..33 {let value=get(env,array,0);if value.is_null(){return;}delete(env,value);}
    }}
}
unsafe extern "system" fn negative_index(env:*mut Env,_:Handle,array:Handle) {
    if let Some(get)=abi::table(env).and_then(|t|t.get_object_array_element){let _=get(env,array,-1);}
}
unsafe extern "system" fn element_handle(env:*mut Env,_:Handle,array:Handle) {
    if let Some(get)=abi::table(env).and_then(|t|t.get_object_array_element){let value=get(env,array,0);let _=get(env,value,0);}
}
unsafe extern "system" fn null_handle(env:*mut Env,_:Handle,_:Handle) {
    if let Some(get)=abi::table(env).and_then(|t|t.get_object_array_element){let _=get(env,core::ptr::null_mut(),0);}
}
unsafe extern "system" fn deleted_array(env:*mut Env,_:Handle,array:Handle) {
    if let Some(table)=abi::table(env) {if let (Some(get),Some(delete))=(table.get_object_array_element,table.delete_local_ref){delete(env,array);let _=get(env,array,0);}}
}
unsafe extern "system" fn color(_: *mut Env,_: Handle,rgb:i32)->i32 {if COVER.load(Relaxed)==31{rgb^0x010203}else{-1}}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32 {
    let Some(env)=abi::env_for(vm) else{return -1;};
    let Some(table)=abi::table(env) else{return -1;};
    let (Some(find),Some(register))=(table.find_class,table.register_natives) else{return -1;};
    let class=find(env,c"dev/ddb/external/ArrayActivity".as_ptr());
    if class.is_null(){return -1;}
    let methods=[
        NativeMethod{name:c"inspect".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)Z".as_ptr(),function:inspect as Handle},
        NativeMethod{name:c"receiverArray".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity;)Z".as_ptr(),function:receiver_array as Handle},
        NativeMethod{name:c"retain".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:retain as Handle},
        NativeMethod{name:c"stale".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:stale as Handle},
        NativeMethod{name:c"bounds".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:bounds as Handle},
        NativeMethod{name:c"deleted".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:deleted as Handle},
        NativeMethod{name:c"exhaust".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:exhaust as Handle},
        NativeMethod{name:c"negativeIndex".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:negative_index as Handle},
        NativeMethod{name:c"elementHandle".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:element_handle as Handle},
        NativeMethod{name:c"nullHandle".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:null_handle as Handle},
        NativeMethod{name:c"deletedArray".as_ptr(),signature:c"([Ldev/ddb/external/ArrayActivity$Entry;)V".as_ptr(),function:deleted_array as Handle},
        NativeMethod{name:c"color".as_ptr(),signature:c"(I)I".as_ptr(),function:color as Handle},
    ];
    if register(env,class,methods.as_ptr(),methods.len() as i32)==0 {abi::VERSION}else{-1}
}
