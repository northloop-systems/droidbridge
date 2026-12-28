#![no_std]

use core::{ffi::c_void, ptr};
type Egl = *mut c_void;
extern "C" {
    fn eglGetDisplay(native: Egl) -> Egl;
    fn eglInitialize(display: Egl, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(
        display: Egl,
        attrs: *const i32,
        config: *mut Egl,
        count: i32,
        found: *mut i32,
    ) -> u32;
    fn eglCreatePbufferSurface(display: Egl, config: Egl, attrs: *const i32) -> Egl;
    fn eglCreateContext(display: Egl, config: Egl, share: Egl, attrs: *const i32) -> Egl;
    fn eglMakeCurrent(display: Egl, draw: Egl, read: Egl, context: Egl) -> u32;
    fn eglSwapBuffers(display: Egl, surface: Egl) -> u32;
    fn eglTerminate(display: Egl) -> u32;
    #[cfg(authored_interaction)]
    fn ddb_surface_resize(width: u32, height: u32) -> u32;
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glGetError() -> u32;
}

extern "C" {
    fn glCreateShader(t: u32) -> u32;
    fn glShaderSource(s: u32, n: i32, p: *const *const u8, l: *const i32);
    fn glCompileShader(s: u32);
    fn glGetShaderiv(s: u32, q: u32, p: *mut i32);
    fn glGetShaderInfoLog(s: u32, n: i32, len: *mut i32, p: *mut u8);
    fn glDeleteShader(s: u32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(p: u32, s: u32);
    fn glLinkProgram(p: u32);
    fn glGetProgramiv(p: u32, q: u32, v: *mut i32);
    fn glGetProgramInfoLog(p: u32, n: i32, len: *mut i32, b: *mut u8);
    fn glUseProgram(p: u32);
    fn glDeleteProgram(p: u32);
    fn glGenBuffers(n: i32, p: *mut u32);
    fn glBindBuffer(t: u32, b: u32);
    fn glBufferData(t: u32, n: isize, p: *const u8, usage: u32);
    fn glDeleteBuffers(n: i32, p: *const u32);
    fn glEnableVertexAttribArray(i: u32);
    fn glVertexAttribPointer(i: u32, size: i32, t: u32, norm: u8, stride: i32, offset: usize);
    fn glDrawElements(mode: u32, n: i32, t: u32, offset: usize);
}
unsafe fn compile(kind: u32, body: &[u8]) -> u32 {
    let shader = glCreateShader(kind);
    let version = b"#version 300 es\n\0";
    let strings = [version.as_ptr(), body.as_ptr()];
    let lengths = [-1, body.len() as i32];
    glShaderSource(shader, 2, strings.as_ptr(), lengths.as_ptr());
    glCompileShader(shader);
    shader
}
const ARRAY: u32 = 0x8892;
const ELEMENT: u32 = 0x8893;
unsafe fn render(x: f32, y: f32) -> bool {
    let mut status = -1;
    let mut log = [0xff; 16];
    let mut n = 0;
    if glCreateShader(0) != 0 || glGetError() != 0x500 {
        return false;
    }
    // A compile failure is reported by status and log, not glGetError.
    let broken = compile(0x8b31, b"bad syntax");
    glGetShaderiv(broken, 0x8b81, &mut status);
    if status != 0 {
        return false;
    }
    glGetShaderiv(broken, 0x8b84, &mut status);
    glGetShaderInfoLog(broken, 16, &mut n, log.as_mut_ptr());
    if status <= 16 || n != 15 || log[0] == 0 || log[15] != 0 || glGetError() != 0 {
        return false;
    }
    glGetShaderInfoLog(broken, 0, &mut n, ptr::null_mut());
    if n != 0 || glGetError() != 0 {
        return false;
    }
    let too_long = 16385;
    glShaderSource(broken, 1, &b"x".as_ptr(), &too_long);
    if glGetError() != 0x501 {
        return false;
    }
    glDeleteShader(broken);
    glCompileShader(broken);
    if glGetError() != 0x501 || glGetError() != 0 {
        return false;
    }
    let vertex = compile(
        0x8b31,
        br"
        layout(location=0) in vec2 pos;
        layout(location=1) in vec3 rgb;
        out highp vec3 tint;
        void main() {
            gl_Position = vec4(pos, 0., 1.);
            tint = rgb;
        }",
    );
    let fragment = compile(
        0x8b30,
        br"
        precision highp float;
        in vec3 tint;
        out vec4 color;
        void main() { color = vec4(tint / 255., 1.); }",
    );
    glGetShaderiv(vertex, 0x8b81, &mut status);
    if status != 1 {
        return false;
    }
    glGetShaderiv(fragment, 0x8b81, &mut status);
    if status != 1 {
        return false;
    }
    let program = glCreateProgram();
    glCompileShader(program);
    if glGetError() != 0x502 {
        return false;
    }
    glAttachShader(program, vertex);
    // Link with the fragment stage missing, then repair the same program.
    glLinkProgram(program);
    glGetProgramiv(program, 0x8b82, &mut status);
    if status != 0 {
        return false;
    }
    glGetProgramiv(program, 0x8b84, &mut status);
    log[15] = 0xff;
    glGetProgramInfoLog(program, 16, &mut n, log.as_mut_ptr());
    if status <= 16 || n != 15 || log[15] != 0 || glGetError() != 0 {
        return false;
    }
    glUseProgram(program);
    if glGetError() != 0x502 {
        return false;
    }
    glAttachShader(program, fragment);
    glLinkProgram(program);
    glGetProgramiv(program, 0x8b82, &mut status);
    if status != 1 {
        return false;
    }
    glDeleteShader(vertex);
    glDeleteShader(fragment);
    glGetShaderiv(vertex, 0x8b80, &mut status);
    if status != 1 {
        return false;
    }
    glUseProgram(program);
    glDeleteProgram(program); // Pending until unbound.
    glGetProgramiv(program, 0x8b80, &mut status);
    if status != 1 || glGetError() != 0 {
        return false;
    }
    let mut buffers = [0; 2];
    glGenBuffers(2, buffers.as_mut_ptr());
    glBindBuffer(ARRAY, buffers[0]);
    glBufferData(ARRAY, -1, ptr::null(), 0x88e4);
    if glGetError() != 0x501 {
        return false;
    }
    glBufferData(ARRAY, 16385, ptr::null(), 0x88e4);
    if glGetError() != 0x501 {
        return false;
    }
    #[cfg(authored_interaction)]
    let (points, indices) = (
        [[-0.65, -0.62], [0., 0.68], [0.65, -0.62]],
        [99u16, 0, 2, 1],
    );
    #[cfg(not(authored_interaction))]
    let (points, indices) = (
        [[-0.75, -0.5], [0.5, 0.75], [0.5, -0.5], [-0.75, 0.75]],
        [99u16, 0, 2, 1, 0, 1, 3],
    );
    let vertices = points.map(|[a, b]| {
        #[cfg(authored_interaction)]
        let red = 208.;
        #[cfg(not(authored_interaction))]
        let red = if a < 0. { 10. } else { 210. };
        [a + x, b + y, red, 64., 32.]
    });
    glBufferData(
        ARRAY,
        core::mem::size_of_val(&vertices) as isize,
        vertices.as_ptr().cast(),
        0x88e4,
    );
    glVertexAttribPointer(0, 2, 0x1406, 0, 20, 0);
    glVertexAttribPointer(1, 3, 0x1406, 0, 20, 8);
    glEnableVertexAttribArray(0);
    glEnableVertexAttribArray(1);
    glBindBuffer(ARRAY, 0);
    glBindBuffer(ELEMENT, buffers[1]);
    glBufferData(
        ELEMENT,
        core::mem::size_of_val(&indices) as isize,
        indices.as_ptr().cast(),
        0x88e4,
    );
    if glGetError() != 0 {
        return false;
    }
    // Index 99 is a sentinel. The real draw skips it with a two-byte offset.
    glDrawElements(4, 1, 0x1403, 0);
    if glGetError() != 0x502 {
        return false;
    }
    glDrawElements(4, 99, 0x1403, 2);
    if glGetError() != 0x502 {
        return false;
    }
    glDrawElements(4, 1, 0x1406, 2);
    if glGetError() != 0x500 {
        return false;
    }
    glDrawElements(4, (indices.len() - 1) as i32, 0x1403, 2);
    if glGetError() != 0 {
        return false;
    }
    glDeleteBuffers(2, buffers.as_ptr());
    glDrawElements(4, 1, 0x1403, 0);
    if glGetError() != 0x502 {
        return false;
    }
    glBindBuffer(ARRAY, buffers[0]);
    if glGetError() != 0x502 {
        return false;
    }
    glDeleteBuffers(2, buffers.as_ptr());
    if glGetError() != 0 {
        return false;
    }
    glUseProgram(0);
    glUseProgram(program);
    glGetError() == 0x501 && glGetError() == 0
}

const RGB: [f32; 3] = [17.0 / 255.0, 34.0 / 255.0, 51.0 / 255.0];

struct SurfacePair {
    display: Egl,
    surface: Egl,
}

unsafe fn setup() -> Result<SurfacePair, i32> {
    if glCreateProgram() != 0 || glGetError() != 0x502 {
        return Err(9);
    }
    let display = eglGetDisplay(ptr::null_mut());
    if display.is_null() {
        return Err(10);
    }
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
    if surface.is_null() {
        return Err(13);
    }
    let context_attrs = [0x3098, 3, 0x3038];
    let context = eglCreateContext(display, config, ptr::null_mut(), context_attrs.as_ptr());
    if context.is_null() {
        return Err(14);
    }
    if eglMakeCurrent(display, surface, surface, context) != 1 {
        return Err(15);
    }
    Ok(SurfacePair { display, surface })
}

#[cfg(not(authored_interaction))]
unsafe fn draw(handles: &SurfacePair) -> i32 {
    glClearColor(RGB[0], RGB[1], RGB[2], 1.0);
    glClear(0x4000);
    if !render(0., 0.) {
        return 19;
    }
    if glGetError() != 0 {
        return 16;
    }
    if eglSwapBuffers(handles.display, handles.surface) != 1 {
        return 17;
    }
    0
}

#[cfg(not(authored_interaction))]
#[no_mangle]
pub extern "C" fn ddb_draw_fixture_triangle() -> i32 {
    unsafe {
        let handles = match setup() {
            Ok(v) => v,
            Err(e) => return e,
        };
        let result = draw(&handles);
        if eglTerminate(handles.display) != 1 {
            return 18;
        }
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
        if display.is_null() || surface.is_null() {
            return None;
        }
        Some(SurfacePair { display, surface })
    }

    fn frame(handles: &SurfacePair) -> i32 {
        unsafe {
            glClearColor(RGB[0], RGB[1], RGB[2], 1.0);
            glClear(0x4000);
            if !render(
                f32::from_bits(X.load(Ordering::Relaxed)),
                f32::from_bits(Y.load(Ordering::Relaxed)),
            ) {
                return 19;
            }
            if glGetError() != 0 {
                return 16;
            }
            if eglSwapBuffers(handles.display, handles.surface) != 1 {
                return 17;
            }
        }
        0
    }

    #[no_mangle]
    pub extern "C" fn ddb_graphics_session_event(event: i32) -> i32 {
        let phase = PHASE.load(Ordering::Relaxed);
        if event == 17 && phase == 0 {
            let handles = match unsafe { setup() } {
                Ok(v) => v,
                Err(e) => return e,
            };
            DISPLAY.store(handles.display as usize, Ordering::Relaxed);
            SURFACE.store(handles.surface as usize, Ordering::Relaxed);
            PHASE.store(1, Ordering::Relaxed);
            return 0;
        }
        let Some(handles) = handles() else {
            return 21;
        };
        match (phase, event) {
            (1, 18) => {
                PHASE.store(2, Ordering::Relaxed);
                frame(&handles)
            }
            (2, 19) => {
                PHASE.store(3, Ordering::Relaxed);
                0
            }
            (3, 20) => {
                PHASE.store(2, Ordering::Relaxed);
                0
            }
            (3, 22) => {
                let done = unsafe { eglTerminate(handles.display) };
                DISPLAY.store(0, Ordering::Relaxed);
                SURFACE.store(0, Ordering::Relaxed);
                PHASE.store(4, Ordering::Relaxed);
                if done == 1 {
                    0
                } else {
                    22
                }
            }
            (2, 100_000..=139_999) => {
                let value = event - 100_000;
                let (action, x, y) = (value / 10_000, (value / 100) % 100, value % 100);
                if action == 1 {
                    return 0;
                }
                if !(0..32).contains(&x) || !(0..24).contains(&y) || (action != 0 && action != 2) {
                    return 23;
                }
                X.store(((x as f32 - 16.0) / 32.0).to_bits(), Ordering::Relaxed);
                Y.store(((12.0 - y as f32) / 24.0).to_bits(), Ordering::Relaxed);
                frame(&handles)
            }
            (2, 1_004_030) => {
                if unsafe { ddb_surface_resize(40, 30) } != 1 {
                    return 24;
                }
                frame(&handles)
            }
            _ => 25,
        }
    }
}
