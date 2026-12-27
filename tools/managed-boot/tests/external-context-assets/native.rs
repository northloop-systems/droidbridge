#![no_std]
use core::{ffi::{c_char,c_void},ptr,sync::atomic::{AtomicPtr,Ordering::Relaxed}};
use ddb_fixture_jni::{self as abi,Env,Handle,Vm,NativeMethod};
extern "C" {
 fn AAssetManager_fromJava(env:*mut Env,obj:Handle)->Handle;
 fn AAssetManager_open(manager:Handle,name:*const c_char,mode:i32)->Handle;
 fn AAsset_read(asset:Handle,out:*mut c_void,count:usize)->i32;
 fn AAsset_close(asset:Handle);
}
static METHOD:AtomicPtr<c_void>=AtomicPtr::new(ptr::null_mut());
unsafe extern "system" fn read(env:*mut Env,_:Handle,ctx:Handle)->i32 {
 let Some(t)=abi::table(env) else{return -1;};
 let (Some(class),Some(method),Some(invoke),Some(delete))=(t.get_object_class,t.get_method_id,t.call_object_method_a,t.delete_local_ref) else{return -2;};
 if !AAssetManager_fromJava(env,ctx).is_null(){return -3;}
 let cls=class(env,ctx);
 let mid=method(env,cls,c"getAssets".as_ptr(),c"()Landroid/content/res/AssetManager;".as_ptr());
 if cls.is_null()||mid.is_null(){return -4;}
 delete(env,cls);
 let manager=invoke(env,ctx,mid,ptr::null());
 if manager.is_null(){return -5;}
 let native=AAssetManager_fromJava(env,manager);
 if native.is_null(){return -6;}
 let file=AAssetManager_open(native,c"fixture/color.bin".as_ptr(),2);
 if file.is_null(){return -7;}
 let mut bytes=[0u8;3];
 if AAsset_read(file,bytes.as_mut_ptr().cast(),3)!=3 || AAsset_read(file,bytes.as_mut_ptr().cast(),1)!=0{return -8;}
 AAsset_close(file);
 delete(env,manager);
 if !AAssetManager_fromJava(env,manager).is_null() || !AAssetManager_open(native,c"fixture/color.bin".as_ptr(),2).is_null(){return -9;}
 METHOD.store(mid,Relaxed);
 i32::from(bytes[0])*65536+i32::from(bytes[1])*256+i32::from(bytes[2])
}
unsafe extern "system" fn wrong(env:*mut Env,_:Handle,ctx:Handle)->i32 {
 let Some(t)=abi::table(env) else{return -1;};
 let (Some(class),Some(method))=(t.get_object_class,t.get_method_id)else{return -1;};
 let cls=class(env,ctx);
 let _=method(env,cls,c"getPackageName".as_ptr(),c"()Ljava/lang/String;".as_ptr());
 -1
}
unsafe extern "system" fn stale(env:*mut Env,_:Handle,ctx:Handle)->i32 {
 let Some(t)=abi::table(env)else{return -1;};
 let Some(call)=t.call_object_method_a else{return -1;};
 let _=call(env,ctx,METHOD.load(Relaxed),ptr::null());
 -1
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32 {
 let Some(env)=abi::env_for(vm)else{return -1;};
 let Some(t)=abi::table(env)else{return -1;};
 let (Some(find),Some(register))=(t.find_class,t.register_natives)else{return -1;};
 let class=find(env,c"dev/ddb/external/ContextAssetActivity".as_ptr());
 let methods=[
 NativeMethod{name:c"read".as_ptr(),signature:c"(Landroid/content/Context;)I".as_ptr(),function:read as Handle},
 NativeMethod{name:c"wrong".as_ptr(),signature:c"(Landroid/content/Context;)I".as_ptr(),function:wrong as Handle},
 NativeMethod{name:c"stale".as_ptr(),signature:c"(Landroid/content/Context;)I".as_ptr(),function:stale as Handle}];
 if !class.is_null() && register(env,class,methods.as_ptr(),3)==0{abi::VERSION}else{-1}
}
