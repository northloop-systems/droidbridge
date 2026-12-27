#![no_std]
use core::{ptr, sync::atomic::{AtomicU32, AtomicUsize, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

extern "C" {
    fn pthread_create(thread: *mut usize, attr: Handle, entry: unsafe extern "C" fn(Handle)->Handle, data: Handle)->i32;
    fn pthread_join(thread: usize, result: *mut Handle)->i32;
    fn ddb_egl_wire(op: u32, a: u32, b: u32, c: u32, d: u32)->u32;
    fn ANativeWindow_fromSurface(env: *mut Env, surface: Handle) -> Handle;
    fn ANativeWindow_getWidth(window: Handle) -> i32;
    fn ANativeWindow_getHeight(window: Handle) -> i32;
    fn ANativeWindow_getFormat(window: Handle) -> i32;
    fn ANativeWindow_release(window: Handle);
    fn eglGetDisplay(native: Handle) -> Handle;
    fn eglInitialize(display: Handle, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(display: Handle, attrs: *const i32, config: *mut Handle, count: i32, found: *mut i32) -> u32;
    fn eglCreateWindowSurface(display: Handle, config: Handle, window: Handle, attrs: *const i32) -> Handle;
    fn eglCreateContext(display: Handle, config: Handle, share: Handle, attrs: *const i32) -> Handle;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> u32;
    fn eglGetCurrentContext() -> Handle;
    fn eglGetCurrentSurface(which: i32) -> Handle;
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glGetError() -> u32;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> u32;
    fn eglTerminate(display: Handle) -> u32;
}
static COLOR: AtomicU32 = AtomicU32::new(u32::MAX);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static DISPLAY: AtomicUsize = AtomicUsize::new(0);
static SURFACE: AtomicUsize = AtomicUsize::new(0);
static CONTEXT: AtomicUsize = AtomicUsize::new(0);
static RETIRED_WINDOW: AtomicUsize = AtomicUsize::new(0);
static RETIRED_SURFACE: AtomicUsize = AtomicUsize::new(0);
static RETIRED_CONTEXT: AtomicUsize = AtomicUsize::new(0);
static FRAMES: AtomicU32 = AtomicU32::new(0);

fn token(slot: &AtomicUsize) -> Handle { ptr::without_provenance_mut(slot.load(Ordering::Relaxed)) }
unsafe fn no_current() -> bool {
    eglGetCurrentContext().is_null() && eglGetCurrentSurface(0x3059).is_null()
        && eglGetCurrentSurface(0x305a).is_null()
}
unsafe fn exact_current(context: Handle, surface: Handle) -> bool {
    !context.is_null() && !surface.is_null() && eglGetCurrentContext()==context
        && eglGetCurrentSurface(0x3059)==surface && eglGetCurrentSurface(0x305a)==surface
        && eglGetCurrentSurface(0).is_null() && eglGetCurrentSurface(-1).is_null()
}
unsafe extern "system" fn color(_: *mut Env, _: Handle, value: i32) {
    COLOR.store(value as u32, Ordering::Relaxed);
}
unsafe extern "system" fn suspended_width(_: *mut Env, _: Handle) -> i32 {
    if !no_current(){return -102;}
    let active=token(&WINDOW);
    if ddb_egl_wire(1,0,0,0,0)!=0 || !eglGetDisplay(ptr::null_mut()).is_null() { return -100; }
    if !active.is_null() && eglSwapBuffers(token(&DISPLAY),token(&SURFACE))!=0 { return -101; }
    ANativeWindow_getWidth(if active.is_null(){token(&RETIRED_WINDOW)}else{active})
}
unsafe fn dimensions(window: Handle) -> i32 {
    let w=ANativeWindow_getWidth(window); let h=ANativeWindow_getHeight(window);
    if !matches!((w,h),(32,24)|(40,30)|(24,16)) || ANativeWindow_getFormat(window)!=1 { return -2; }
    w<<16|h
}
#[repr(C)]
struct ForeignCheck { env: *mut Env, surface: Handle, window: Handle, result: i32 }
unsafe extern "C" fn foreign_check(data: Handle)->Handle {
    let state=&mut *data.cast::<ForeignCheck>();
    if !no_current(){state.result=-25;return ptr::null_mut();}
    let foreign=ANativeWindow_fromSurface(state.env,state.surface);
    if !foreign.is_null() {
        ANativeWindow_release(foreign);
        state.result=-21;
    } else if ANativeWindow_getWidth(state.window)!=-22 || ddb_egl_wire(1,0,0,0,0)!=0 {
        state.result=-22;
    } else { state.result=0; }
    ptr::null_mut()
}
unsafe fn verify_foreign(env: *mut Env, surface: Handle, window: Handle)->bool {
    let mut check=ForeignCheck{env,surface,window,result:-23};
    let mut worker=0usize;
    pthread_create(&mut worker,ptr::null_mut(),foreign_check,ptr::addr_of_mut!(check).cast())==0
        && pthread_join(worker,ptr::null_mut())==0 && check.result==0
}
unsafe extern "system" fn bind(env: *mut Env, _: Handle, surface: Handle) -> i32 {
    if !no_current(){return -25;}
    if !token(&WINDOW).is_null() || !ANativeWindow_fromSurface(env,ptr::null_mut()).is_null(){return -1;}
    let window=ANativeWindow_fromSurface(env,surface);
    if window.is_null(){return -1;}
    let geometry=dimensions(window);
    if geometry<0{return geometry;}
    if !verify_foreign(env,surface,window){return -24;}
    let retired=token(&RETIRED_WINDOW);
    if !retired.is_null() && (retired==window || ANativeWindow_getWidth(retired)!=-22){return -10;}
    let display=eglGetDisplay(ptr::null_mut());
    let (mut major,mut minor)=(0,0);
    if display.is_null()||eglInitialize(display,&mut major,&mut minor)!=1{return -3;}
    let mut config=ptr::null_mut();
    let mut found=0;
    let attrs=[0x3033,4,0x3040,0x40,0x3038];
    if eglChooseConfig(display,attrs.as_ptr(),&mut config,1,&mut found)!=1 || found!=1||config.is_null(){return -4;}
    let egl_surface=eglCreateWindowSurface(display,config,window,ptr::null());
    let attrs=[0x3098,3,0x3038];
    let context=eglCreateContext(display,config,ptr::null_mut(),attrs.as_ptr());
    if egl_surface.is_null() || context.is_null(){return -5;}
    if !no_current(){return -26;}
    let old_s=token(&RETIRED_SURFACE); let old_c=token(&RETIRED_CONTEXT);
    if !old_s.is_null() && (old_s==egl_surface || old_c==context
        || eglSwapBuffers(display,old_s)!=0 || eglMakeCurrent(display,egl_surface,egl_surface,old_c)!=0){return -6;}
    if eglMakeCurrent(display,egl_surface,egl_surface,context)!=1{return -7;}
    if !exact_current(context,egl_surface){return -27;}
    if !verify_foreign(env,surface,window){return -28;}
    if eglMakeCurrent(display,egl_surface,egl_surface,ptr::null_mut())!=0
        || !exact_current(context,egl_surface){return -29;}
    WINDOW.store(window.addr(),Ordering::Relaxed);
    DISPLAY.store(display.addr(),Ordering::Relaxed);
    SURFACE.store(egl_surface.addr(),Ordering::Relaxed);
    CONTEXT.store(context.addr(),Ordering::Relaxed);
    geometry // deliberately no swap in this bind-only call
}
unsafe fn verify_window(env: *mut Env, surface: Handle) -> Option<Handle> {
    let window=token(&WINDOW);
    let actual=ANativeWindow_fromSurface(env,surface);
    if actual.is_null(){return None;}
    ANativeWindow_release(actual);
    if window.is_null() || actual!=window {return None;}
    Some(window)
}
unsafe extern "system" fn render(env:*mut Env,_:Handle,surface:Handle)->i32{
    let Some(window)=verify_window(env,surface) else{return -11;};
    let geometry=dimensions(window);
    if geometry<0{return geometry;}
    if !exact_current(token(&CONTEXT),token(&SURFACE)){return -30;}
    let rgb=COLOR.load(Ordering::Relaxed);
    if rgb>0xffffff{return -12;}
    let value=match FRAMES.fetch_add(1,Ordering::Relaxed){
        0=>rgb,1=>((rgb<<8)|(rgb>>16))&0xffffff,2=>((rgb<<16)|(rgb>>8))&0xffffff,3=>rgb^0x010203,_=>return -13
    };
    // Same EGL context and surface retained from the earlier typed bind.
    glClearColor(((value>>16)&255)as f32/255.,((value>>8)&255)as f32/255.,(value&255)as f32/255.,1.);
    glClear(0x4000);
    if glGetError()!=0 || eglSwapBuffers(token(&DISPLAY),token(&SURFACE))!=1{return -14;}
    geometry
}
unsafe extern "system" fn retire(env:*mut Env,_:Handle,surface:Handle)->i32{
    let Some(window)=verify_window(env,surface) else{return -15;};
    let geometry=dimensions(window);
    if geometry<0{return geometry;}
    if !exact_current(token(&CONTEXT),token(&SURFACE)){return -31;}
    if eglTerminate(token(&DISPLAY))!=1{return -16;}
    if !no_current(){return -32;}
    ANativeWindow_release(window);
    RETIRED_WINDOW.store(WINDOW.swap(0,Ordering::Relaxed),Ordering::Relaxed);
    RETIRED_SURFACE.store(SURFACE.swap(0,Ordering::Relaxed),Ordering::Relaxed);
    RETIRED_CONTEXT.store(CONTEXT.swap(0,Ordering::Relaxed),Ordering::Relaxed);
    DISPLAY.store(0,Ordering::Relaxed);
    geometry
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/PersistentRenderer".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"setColor".as_ptr(), signature: c"(I)V".as_ptr(), function: color as Handle },
        NativeMethod { name: c"bind".as_ptr(), signature: c"(Landroid/view/Surface;)I".as_ptr(), function: bind as Handle },
        NativeMethod { name: c"render".as_ptr(), signature: c"(Landroid/view/Surface;)I".as_ptr(), function: render as Handle },
        NativeMethod { name: c"retire".as_ptr(), signature: c"(Landroid/view/Surface;)I".as_ptr(), function: retire as Handle },
        NativeMethod { name: c"suspendedWidth".as_ptr(), signature: c"()I".as_ptr(), function: suspended_width as Handle },
    ];
    if register(env, class, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
