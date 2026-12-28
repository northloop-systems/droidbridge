#![no_std]
use core::{ptr, sync::atomic::{AtomicU32, AtomicUsize, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

extern "C" {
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
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glGetError() -> u32;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> u32;
    fn eglTerminate(display: Handle) -> u32;
}
static COLOR: AtomicU32 = AtomicU32::new(u32::MAX);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicU32 = AtomicU32::new(0);
static PREVIOUS_SURFACE: AtomicUsize = AtomicUsize::new(0);
static PREVIOUS_CONTEXT: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn color(_: *mut Env, _: Handle, value: i32) {
    COLOR.store(value as u32, Ordering::Relaxed);
}
unsafe extern "system" fn stale_width(_: *mut Env, _: Handle) -> i32 {
    ANativeWindow_getWidth(ptr::without_provenance_mut(WINDOW.load(Ordering::Relaxed)))
}
unsafe fn draw(window: Handle, call: u32) -> i32 {
    let width = ANativeWindow_getWidth(window);
    let height = ANativeWindow_getHeight(window);
    let expected=match call {0=>(32,24),1=>(40,30),2=>(24,16),_=>return -2};
    if (width,height)!=expected || ANativeWindow_getFormat(window)!=1{return -2;}
    let display = eglGetDisplay(ptr::null_mut());
    let (mut major, mut minor) = (0, 0);
    if display.is_null() || eglInitialize(display, &mut major, &mut minor) != 1 { return -3; }
    let mut config = ptr::null_mut();
    let mut found = 0;
    let attrs = [0x3033, 4, 0x3040, 0x40, 0x3038];
    if eglChooseConfig(display, attrs.as_ptr(), &mut config, 1, &mut found) != 1 || found != 1 || config.is_null() {
        return -4;
    }
    let surface = eglCreateWindowSurface(display, config, window, ptr::null());
    if surface.is_null() { return -5; }
    let attrs = [0x3098, 3, 0x3038];
    let context = eglCreateContext(display, config, ptr::null_mut(), attrs.as_ptr());
    if context.is_null() {
        let _=eglTerminate(display);
        return -6;
    }
    let old_surface=PREVIOUS_SURFACE.swap(surface.addr(),Ordering::Relaxed);
    let old_context=PREVIOUS_CONTEXT.swap(context.addr(),Ordering::Relaxed);
    if old_surface!=0 || old_context!=0 {
        if old_surface==0 || old_context==0 || old_surface==surface.addr() || old_context==context.addr()
            || eglSwapBuffers(display,ptr::without_provenance_mut(old_surface))!=0
            || eglMakeCurrent(display,surface,surface,ptr::without_provenance_mut(old_context))!=0 {
            let _=eglTerminate(display);
            return -11;
        }
    }
    if eglMakeCurrent(display, surface, surface, context) != 1 {
        let _ = eglTerminate(display);
        return -6;
    }
    let rgb = COLOR.load(Ordering::Relaxed);
    if rgb > 0xffffff { let _ = eglTerminate(display); return -7; }
    let colors=match call {
        0=>[rgb, ((rgb<<8)|(rgb>>16))&0xffffff],
        1=>[((rgb<<16)|(rgb>>8))&0xffffff, 0],
        2=>[rgb^0x010203,0],
        _=>return -2,
    };
    let count=if call==0{2}else{1};
    let mut posted=true;
    for value in &colors[..count] {
        glClearColor(((value>>16)&255) as f32/255.,((value>>8)&255) as f32/255.,(value&255) as f32/255.,1.);
        glClear(0x4000);
        if glGetError()!=0 || eglSwapBuffers(display,surface)!=1 {posted=false;break;}
    }
    let terminated = eglTerminate(display) == 1;
    if !posted || !terminated { return -8; }
    (width << 16) | height
}
unsafe extern "system" fn present(env: *mut Env, _: Handle, surface: Handle) -> i32 {
    if !ANativeWindow_fromSurface(env, ptr::null_mut()).is_null() { return -9; }
    let window = ANativeWindow_fromSurface(env, surface);
    if window.is_null() { return -1; }
    let previous=WINDOW.swap(window.addr(),Ordering::Relaxed);
    if previous!=0 && (previous==window.addr() || ANativeWindow_getWidth(ptr::without_provenance_mut(previous))!=-22){
        ANativeWindow_release(window);return -10;
    }
    let call=CALLS.fetch_add(1,Ordering::Relaxed);
    let result=draw(window,call);
    ANativeWindow_release(window);
    result
}

#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut Vm, _: Handle) -> i32 {
    let Some(env) = abi::env_for(vm) else { return -1; };
    let Some(table) = abi::table(env) else { return -1; };
    let (Some(find), Some(register)) = (table.find_class, table.register_natives) else { return -1; };
    let class = find(env, c"dev/ddb/external/SurfaceRenderer".as_ptr());
    if class.is_null() { return -1; }
    let methods = [
        NativeMethod { name: c"setColor".as_ptr(), signature: c"(I)V".as_ptr(), function: color as Handle },
        NativeMethod { name: c"present".as_ptr(), signature: c"(Landroid/view/Surface;)I".as_ptr(), function: present as Handle },
        NativeMethod { name: c"staleWindowWidth".as_ptr(), signature: c"()I".as_ptr(), function: stale_width as Handle },
    ];
    if register(env, class, methods.as_ptr(), methods.len() as i32) == 0 { abi::VERSION } else { -1 }
}
