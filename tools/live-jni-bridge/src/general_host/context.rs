//! The installed asset profile exposes only the actual current Context's
//! getAssets() method. No method name, descriptor or raw JNI handle is
//! accepted from the guest control channel.
use super::{abi, Env, Handle, LocalRef, no_exception, admitted_asset_manager};
use std::{io::{BufRead,Write}, ptr};

pub(super) unsafe fn admitted(env: *mut Env, context: Handle) -> Option<()> {
    if context.is_null() { eprintln!("DDB Context asset admission refused: null Context"); return None; }
    let t = abi::table(env)?;
    let runtime = t.find_class?(env, c"ddb/runtime/ManagedProcess".as_ptr());
    if runtime.is_null() { return None; }
    let runtime = LocalRef { table:t, env, reference:runtime };
    let mid = t.get_static_method_id?(env,runtime.reference,c"ddbIsCurrentContext".as_ptr(),
        c"(Landroid/content/Context;)Z".as_ptr());
    if mid.is_null() || !no_exception(t,env) {return None;}
    #[repr(C)] union Value { object:Handle, long:i64 }
    let v=Value{object:context};
    if t.call_static_boolean_method_a?(env,runtime.reference,mid,ptr::addr_of!(v).cast())!=1
        || !no_exception(t,env) {
        eprintln!("DDB Context asset admission refused: not current open managed Context");
        return None;
    }
    Some(())
}

pub(super) unsafe fn reply(env:*mut Env, context:Handle, reader:&mut impl BufRead, writer:&mut impl Write) -> Option<String> {
    admitted(env,context)?;
    if super::read_line(reader).ok()?.as_str()!="CONTEXT_LOOKUP" {return None;}
    let t=abi::table(env)?;
    let class=t.get_object_class?(env,context);
    if class.is_null(){return None;}
    let class=LocalRef{table:t,env,reference:class};
    let mid=t.get_method_id?(env,class.reference,c"getAssets".as_ptr(),c"()Landroid/content/res/AssetManager;".as_ptr());
    if mid.is_null() || !no_exception(t,env){return None;}
    writeln!(writer,"CONTEXT_METHOD").ok()?;writer.flush().ok()?;
    if super::read_line(reader).ok()?.as_str()!="CONTEXT_GET_ASSETS" {return None;}
    admitted(env,context)?;
    let manager=t.call_object_method_a?(env,context,mid,ptr::null());
    if manager.is_null() || !no_exception(t,env){
        eprintln!("DDB Context.getAssets returned null or failed");
        return None;
    }
    let manager=LocalRef{table:t,env,reference:manager};
    if admitted_asset_manager(env,manager.reference).is_none() {
        eprintln!("DDB Context.getAssets returned a non-current or closed AssetManager");
        return None;
    }
    writeln!(writer,"CONTEXT_ASSETS_READY").ok()?;writer.flush().ok()?;
    let result=super::read_line(reader).ok()?;
    if !result.starts_with("GENERAL_RETURN ") {return None;}
    admitted(env,context)?;
    admitted_asset_manager(env,manager.reference)?;
    Some(result)
}
