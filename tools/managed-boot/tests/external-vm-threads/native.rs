#![no_std]
use core::{ptr,sync::atomic::{AtomicPtr,AtomicU32,Ordering}};
use ddb_fixture_jni::{self as abi,Env,Handle,NativeMethod,Vm};

extern "C" {
    fn pthread_create(thread:*mut usize, attr:Handle, entry:unsafe extern "C" fn(Handle)->Handle, data:Handle)->i32;
    fn pthread_join(thread:usize,result:*mut Handle)->i32;
}
static VM:AtomicPtr<Vm>=AtomicPtr::new(ptr::null_mut());
static SUCCESSFUL:AtomicU32=AtomicU32::new(0);
#[repr(C)]
struct Context { vm:*mut Vm, owner:*mut Env, mode:i32, result:i32 }

unsafe fn checks(context:&mut Context)->i32 {
    let vm=context.vm;
    let Some(invoke)=vm.as_ref().and_then(|v|v.slots.as_ref()) else {return -1;};
    let (Some(get),Some(attach),Some(detach))=(invoke.get_env,invoke.attach_current_thread,invoke.detach_current_thread)
        else{return -2;};
    if context.mode==2 {
        let Some(t)=abi::table(context.owner) else{return -3;};
        if let Some(version)=t.get_version { let _=version(context.owner); }
        return -4; // The wrong-thread call must never be accepted.
    }
    let mut detached:Handle=context.owner.cast();
    if get(vm,&mut detached,abi::VERSION)!=-2 || !detached.is_null(){return -5;}
    let mut worker:Handle=ptr::null_mut();
    if attach(vm,&mut worker,ptr::null_mut())!=0 || worker.is_null() || worker==context.owner.cast(){return -6;}
    let env=worker.cast::<Env>();
    let Some(table)=abi::table(env) else{return -7;};
    let (Some(version),Some(java_vm))=(table.get_version,table.get_java_vm) else{return -8;};
    if version(env)!=0x00150000{return -9;}
    let mut actual_vm=ptr::null_mut();
    if java_vm(env,&mut actual_vm)!=0 || actual_vm!=vm{return -10;}
    let mut repeated:Handle=ptr::null_mut();
    if attach(vm,&mut repeated,ptr::null_mut())!=0 || repeated!=worker{return -11;}
    repeated=ptr::null_mut();
    if get(vm,&mut repeated,abi::VERSION)!=0 || repeated!=worker{return -12;}
    if context.mode==1 {return 0;} // Deliberately omit detach; session gate must reject.
    if detach(vm)!=0{return -13;}
    detached=worker;
    if get(vm,&mut detached,abi::VERSION)!=-2||!detached.is_null(){return -14;}
    0
}
unsafe extern "C" fn worker(data:Handle)->Handle {
    let context=&mut *data.cast::<Context>();
    context.result=checks(context);
    ptr::null_mut()
}
unsafe extern "system" fn round_trip(env:*mut Env,_:Handle,mode:i32)->i32 {
    let vm=VM.load(Ordering::Acquire);
    if vm.is_null() || abi::env_for(vm)!=Some(env){return -15;}
    let mut context=Context{vm,owner:env,mode,result:-16};
    let mut id=0;
    if pthread_create(&mut id,ptr::null_mut(),worker,ptr::addr_of_mut!(context).cast())!=0{return -17;}
    if pthread_join(id,ptr::null_mut())!=0{return -18;}
    if abi::env_for(vm)!=Some(env){return -19;}
    if context.result==0 && mode==0 { SUCCESSFUL.fetch_add(1,Ordering::Relaxed); }
    context.result
}
unsafe extern "system" fn color(_: *mut Env,_:Handle,input:i64)->i64 {
    if SUCCESSFUL.load(Ordering::Relaxed)==2 {input^0x010203}else{-1}
}
#[cfg(late_attach)]
unsafe extern "C" fn late_worker(data:Handle)->Handle {
    let vm=data.cast::<Vm>();
    if let Some(attach)=vm.as_ref().and_then(|v|v.slots.as_ref()).and_then(|v|v.attach_current_thread){
        let mut env=ptr::null_mut();
        // No admitted JNI invocation is active during JNI_OnLoad.
        // Even a denied call must taint the attempted startup.
        if attach(vm,&mut env,ptr::null_mut())==0{return vm.cast();}
    }
    ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32 {
    let Some(env)=abi::env_for(vm) else{return -1;};
    #[cfg(late_attach)]
    {
        let mut worker=0;
        let mut result=ptr::null_mut();
        if pthread_create(&mut worker,ptr::null_mut(),late_worker,vm.cast())!=0
            || pthread_join(worker,&mut result)!=0 || !result.is_null(){return -1;}
    }
    let Some(t)=abi::table(env) else{return -1;};
    let (Some(find),Some(register))=(t.find_class,t.register_natives) else{return -1;};
    let owner=find(env,c"dev/ddb/external/ThreadBridge".as_ptr());
    if owner.is_null(){return -1;}
    let methods=[
        NativeMethod{name:c"roundTrip".as_ptr(),signature:c"(I)I".as_ptr(),function:round_trip as Handle},
        NativeMethod{name:c"color".as_ptr(),signature:c"(J)J".as_ptr(),function:color as Handle},
    ];
    VM.store(vm,Ordering::Release);
    if register(env,owner,methods.as_ptr(),methods.len() as i32)==0{abi::VERSION}else{-1}
}
