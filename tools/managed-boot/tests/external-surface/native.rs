#![no_std]
use core::{ptr, sync::atomic::{AtomicU32, AtomicUsize, Ordering}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};

extern "C" {
    fn pthread_create(thread: *mut usize, attr: Handle, entry: unsafe extern "C" fn(Handle)->Handle, data: Handle)->i32;
    fn pthread_join(thread: usize, result: *mut Handle)->i32;
    fn eglGetCurrentContext() -> Handle;
    fn eglGetCurrentSurface(which: i32) -> Handle;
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

unsafe fn no_current() -> bool {
    eglGetCurrentContext().is_null() && eglGetCurrentSurface(0x3059).is_null()
        && eglGetCurrentSurface(0x305a).is_null()
}
#[repr(C)]
struct ForeignCheck { window: Handle, result: i32 }
unsafe extern "C" fn foreign_check(data: Handle)->Handle {
    let state=&mut *data.cast::<ForeignCheck>();
    state.result=if no_current() && ANativeWindow_getWidth(state.window)==-22
        && eglGetDisplay(ptr::null_mut()).is_null() {0} else {-1};
    ptr::null_mut()
}
unsafe fn verify_foreign(window: Handle)->bool {
    let mut check=ForeignCheck{window,result:-2};
    let mut worker=0usize;
    pthread_create(&mut worker,ptr::null_mut(),foreign_check,ptr::addr_of_mut!(check).cast())==0
        && pthread_join(worker,ptr::null_mut())==0 && check.result==0
}
unsafe extern "system" fn color(_: *mut Env, _: Handle, value: i32) {
    COLOR.store(value as u32, Ordering::Relaxed);
}
unsafe extern "system" fn stale_width(_: *mut Env, _: Handle) -> i32 {
    if !no_current(){return -100;}
    ANativeWindow_getWidth(ptr::without_provenance_mut(WINDOW.load(Ordering::Relaxed)))
}
unsafe fn draw(window: Handle) -> i32 {
    if !no_current(){return -101;}
    let width = ANativeWindow_getWidth(window);
    let height = ANativeWindow_getHeight(window);
    if width != 40 || height != 30 || ANativeWindow_getFormat(window) != 1 { return -2; }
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
    if context.is_null() || !no_current() || eglMakeCurrent(display, surface, surface, context) != 1 {
        let _ = eglTerminate(display);
        return -6;
    }
    if eglGetCurrentContext()!=context || eglGetCurrentSurface(0x3059)!=surface
        || eglGetCurrentSurface(0x305a)!=surface || !eglGetCurrentSurface(0).is_null()
        || !verify_foreign(window) { return -102; }
    let rgb = COLOR.load(Ordering::Relaxed);
    if rgb > 0xffffff { let _ = eglTerminate(display); return -7; }
    glClearColor(((rgb >> 16) & 255) as f32 / 255.,
        ((rgb >> 8) & 255) as f32 / 255., (rgb & 255) as f32 / 255., 1.);
    glClear(0x4000);
    let clean = glGetError() == 0;
    let posted = clean && eglSwapBuffers(display, surface) == 1;
    let terminated = eglTerminate(display) == 1;
    if !posted || !terminated || !no_current() { return -8; }
    (width << 16) | height
}
unsafe extern "system" fn present(env: *mut Env, _: Handle, surface: Handle) -> i32 {
    if !ANativeWindow_fromSurface(env, ptr::null_mut()).is_null() { return -9; }
    let window = ANativeWindow_fromSurface(env, surface);
    if window.is_null() { return -1; }
    WINDOW.store(window.addr(), Ordering::Relaxed);
    let result = draw(window);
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
