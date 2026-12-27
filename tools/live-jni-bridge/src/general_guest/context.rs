//! Closed Context.getAssets JNI path, authorized by the actual host JVM.
use super::{g, Env, Handle, State, AssetScope, owner_state, ptr, emit, read_name, equals};
use core::ffi::{c_char,c_void};

pub(super) struct ContextState {
    pub scope: Option<AssetScope>,
    pub class_issued: bool,
    pub looked_up: bool,
    pub acquired: bool,
    pub live: bool,
    method: [u8;g::MAX_CALLS],
    manager: [u8;g::MAX_CALLS],
}
impl ContextState {
    pub const fn new(scope:Option<AssetScope>)->Self {
        Self{scope,class_issued:false,looked_up:false,acquired:false,live:false,method:[0;g::MAX_CALLS],manager:[0;g::MAX_CALLS]}
    }
    fn reset(&mut self){
        self.class_issued=false;self.looked_up=false;self.acquired=false;self.live=false;
    }
    pub fn manager(&mut self,call:usize)->Handle { ptr::addr_of_mut!(self.manager[call]).cast() }
}
fn fail(s:&mut State,message:&[u8])->Handle {
    s.failed=true;
    unsafe {super::super::write(2,message.as_ptr(),message.len());}
    ptr::null_mut()
}
fn context_call(s:&State)->bool {s.active_method.is_some_and(|id|s.plan.methods[id].signature==g::CONTEXT_ASSETS) && !s.failed}
fn exchange(message:&[u8], expected:&[u8])->bool {
    let mut buf=[0u8;32];
    emit(message) && read_name(&mut buf)==Some(expected.len()) && &buf[..expected.len()]==expected
}
pub(super) unsafe extern "system" fn get_method_id(env:*mut Env,class:Handle,name:*const c_char,signature:*const c_char)->Handle {
    let Some(s)=owner_state(env) else{return ptr::null_mut();};
    if !context_call(s) {
        return super::callbacks::get_method_id(env,class,name,signature);
    }
    if !s.argument_live || !s.argument_class_live || class != ptr::addr_of_mut!(s.argument_class_tokens[s.call]).cast()
        || s.context.looked_up || !equals(name,b"getAssets\0") || !equals(signature,b"()Landroid/content/res/AssetManager;\0")
        || !exchange(b"CONTEXT_LOOKUP\n",b"CONTEXT_METHOD") {
        return fail(s,b"DDB Context.getAssets lookup refused: wrong, stale or unadmitted class/method\n");
    }
    s.context.looked_up=true;
    ptr::addr_of_mut!(s.context.method[s.call]).cast()
}
pub(super) unsafe extern "system" fn call_object(env:*mut Env, receiver:Handle, method:Handle,_:*const c_void)->Handle {
    let Some(s)=owner_state(env) else{return ptr::null_mut();};
    if !context_call(s) || !s.argument_live || receiver!=ptr::addr_of_mut!(s.argument_tokens[s.call]).cast()
        || !s.context.looked_up || method!=ptr::addr_of_mut!(s.context.method[s.call]).cast() || s.context.acquired
        || !exchange(b"CONTEXT_GET_ASSETS\n",b"CONTEXT_ASSETS_READY") {
        return fail(s,b"DDB Context.getAssets invocation refused: wrong or stale method/receiver\n");
    }
    let token=s.context.manager(s.call);
    if s.context.scope.is_none_or(|scope|(scope.begin)(env.cast(),token)!=0){
        s.failed=true;return ptr::null_mut();
    }
    s.context.acquired=true;s.context.live=true;token
}
pub(super) unsafe fn delete(env:*mut Env,s:&mut State,reference:Handle)->bool {
    if !s.context.live || reference!=s.context.manager(s.call){return false;}
    if s.context.scope.is_none_or(|scope|(scope.end)(env.cast(),reference)!=0){s.failed=true;}
    s.context.live=false;true
}
pub(super) unsafe fn finish(env:*mut Env,s:&mut State)->Option<()> {
    if !s.context.acquired{return None;}
    if s.context.live {
        let token=s.context.manager(s.call);
        if (s.context.scope?.end)(env.cast(),token)!=0{return None;}
    }
    s.context.reset();Some(())
}
