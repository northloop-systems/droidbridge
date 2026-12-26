#![no_std]

use core::{ffi::c_void, ptr};
type Egl = *mut c_void;
extern "C" {
    fn eglGetDisplay(native: Egl) -> Egl;
    fn eglInitialize(display: Egl, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(display: Egl, attrs: *const i32, config: *mut Egl, count: i32, found: *mut i32) -> u32;
    fn eglCreatePbufferSurface(display: Egl, config: Egl, attrs: *const i32) -> Egl;
    fn eglCreateContext(display: Egl, config: Egl, share: Egl, attrs: *const i32) -> Egl;
    fn eglMakeCurrent(display: Egl, draw: Egl, read: Egl, context: Egl) -> u32;
    fn eglSwapBuffers(display: Egl, surface: Egl) -> u32;
    fn eglTerminate(display: Egl) -> u32;
    #[cfg(authored_interaction)]
    fn ddb_surface_shift(x: f32, y: f32) -> u32;
    #[cfg(authored_interaction)]
    fn ddb_surface_resize(width: u32, height: u32) -> u32;
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glDrawArrays(mode: u32, first: i32, count: i32);
    fn glGetError() -> u32;
}

const RGB: [f32; 3] = [17.0 / 255.0, 34.0 / 255.0, 51.0 / 255.0];

struct SurfacePair {
    display: Egl,
    surface: Egl,
}

unsafe fn setup() -> Result<SurfacePair, i32> {
        let display = eglGetDisplay(ptr::null_mut());
        if display.is_null() { return Err(10); }
        let (mut major, mut minor) = (0, 0);
        if eglInitialize(display, &mut major, &mut minor) != 1 || (major, minor) != (1, 5) {
            return Err(11);
        }
        let mut config = ptr::null_mut();
        let mut found = 0;
        if eglChooseConfig(display, ptr::null(), &mut config, 1, &mut found) != 1 || found != 1 {
            return Err(12);
        }
        let surface_attrs = [0x3057, 32, 0x3056, 24, 0x3038];
        let surface = eglCreatePbufferSurface(display, config, surface_attrs.as_ptr());
        if surface.is_null() { return Err(13); }
        let context_attrs = [0x3098, 3, 0x3038];
        let context = eglCreateContext(display, config, ptr::null_mut(), context_attrs.as_ptr());
        if context.is_null() { return Err(14); }
        if eglMakeCurrent(display, surface, surface, context) != 1 { return Err(15); }
    Ok(SurfacePair { display, surface })
}

#[cfg(not(authored_interaction))]
unsafe fn draw(handles: &SurfacePair) -> i32 {
    glClearColor(RGB[0], RGB[1], RGB[2], 1.0);
    glClear(0x4000);
    glDrawArrays(4, 0, 3);
    if glGetError() != 0 { return 16; }
    if eglSwapBuffers(handles.display, handles.surface) != 1 { return 17; }
    0
}

#[cfg(not(authored_interaction))]
#[no_mangle]
pub extern "C" fn ddb_draw_fixture_triangle() -> i32 {
    unsafe {
        let handles = match setup() { Ok(v) => v, Err(e) => return e };
        let result = draw(&handles);
        if eglTerminate(handles.display) != 1 { return 18; }
        result
    }
}

#[cfg(authored_interaction)]
mod interaction {
    use super::*;
    use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

    // One isolated app rendering thread owns each instance of this shim.
    static DISPLAY: AtomicUsize = AtomicUsize::new(0);
    static SURFACE: AtomicUsize = AtomicUsize::new(0);
    static X: AtomicU32 = AtomicU32::new(0);
    static Y: AtomicU32 = AtomicU32::new(0);
    static PHASE: AtomicU32 = AtomicU32::new(0);

    fn handles() -> Option<SurfacePair> {
        let display = DISPLAY.load(Ordering::Relaxed) as Egl;
        let surface = SURFACE.load(Ordering::Relaxed) as Egl;
        if display.is_null() || surface.is_null() { return None; }
        Some(SurfacePair { display, surface })
    }

    fn set_shift() -> i32 {
        if unsafe { ddb_surface_shift(f32::from_bits(X.load(Ordering::Relaxed)), f32::from_bits(Y.load(Ordering::Relaxed))) } != 1 {
            return 19;
        }
        0
    }

    fn frame(handles: &SurfacePair) -> i32 {
        unsafe {
            glClearColor(RGB[0], RGB[1], RGB[2], 1.0);
            glClear(0x4000);
            if set_shift() != 0 { return 19; }
            glDrawArrays(4, 0, 3);
            if glGetError() != 0 { return 16; }
            if eglSwapBuffers(handles.display, handles.surface) != 1 { return 17; }
        }
        0
    }

    #[no_mangle]
    pub extern "C" fn ddb_graphics_session_event(event: i32) -> i32 {
        let phase = PHASE.load(Ordering::Relaxed);
        if event == 17 && phase == 0 {
            let handles = match unsafe { setup() } { Ok(v) => v, Err(e) => return e };
            DISPLAY.store(handles.display as usize, Ordering::Relaxed);
            SURFACE.store(handles.surface as usize, Ordering::Relaxed);
            PHASE.store(1, Ordering::Relaxed);
            return 0;
        }
        let Some(handles) = handles() else { return 21; };
        match (phase, event) {
            (1, 18) => { PHASE.store(2, Ordering::Relaxed); frame(&handles) }
            (2, 19) => { PHASE.store(3, Ordering::Relaxed); 0 }
            (3, 20) => { PHASE.store(2, Ordering::Relaxed); 0 }
            (3, 22) => {
                let done = unsafe { eglTerminate(handles.display) };
                DISPLAY.store(0, Ordering::Relaxed);
                SURFACE.store(0, Ordering::Relaxed);
                PHASE.store(4, Ordering::Relaxed);
                if done == 1 { 0 } else { 22 }
            }
            (2, 100_000..=139_999) => {
                let value = event - 100_000;
                let (action, x, y) = (value / 10_000, (value / 100) % 100, value % 100);
                if action == 1 { return 0; }
                if !(0..32).contains(&x) || !(0..24).contains(&y) || (action != 0 && action != 2) {
                    return 23;
                }
                X.store(((x as f32 - 16.0) / 32.0).to_bits(), Ordering::Relaxed);
                Y.store(((12.0 - y as f32) / 24.0).to_bits(), Ordering::Relaxed);
                frame(&handles)
            }
            (2, 1_004_030) => {
                if unsafe { ddb_surface_resize(40,30) } != 1 { return 24; }
                frame(&handles)
            }
            _ => 25,
        }
    }
}
