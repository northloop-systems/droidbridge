use std::{ffi::{c_char, c_void, CStr}, io::{self, Read, Write}, ptr};

type Egl = *mut c_void;
type Int = i32;
const NONE: Int = 0x3038;
const PBUFFER_BIT: Int = 1;
const ES3_BIT: Int = 0x40;
const WIDTH: usize = 32;
const HEIGHT: usize = 24;
const RESIZED: (usize, usize) = (40, 30);

#[link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn eglGetPlatformDisplay(platform: u32, native: Egl, attributes: *const isize) -> Egl;
    fn eglInitialize(d: Egl, major: *mut Int, minor: *mut Int) -> u32;
    fn eglBindAPI(api: u32) -> u32;
    fn eglChooseConfig(d: Egl, attributes: *const Int, config: *mut Egl, size: Int, found: *mut Int) -> u32;
    fn eglCreatePbufferSurface(d: Egl, config: Egl, attrs: *const Int) -> Egl;
    fn eglCreateContext(d: Egl, config: Egl, share: Egl, attrs: *const Int) -> Egl;
    fn eglMakeCurrent(d: Egl, draw: Egl, read: Egl, context: Egl) -> u32;
    fn eglSwapBuffers(d: Egl, surface: Egl) -> u32;
    fn eglDestroyContext(d: Egl, context: Egl) -> u32;
    fn eglDestroySurface(d: Egl, surface: Egl) -> u32;
    fn eglTerminate(d: Egl) -> u32;
    fn eglGetError() -> Int;
}

#[link(name = "libGLESv2.so.2", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn glGetString(name: u32) -> *const c_char;
    fn glGetError() -> u32;
    fn glDisable(cap: u32);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glCreateShader(kind: u32) -> u32;
    fn glShaderSource(shader: u32, count: i32, strings: *const *const c_char, lengths: *const i32);
    fn glCompileShader(shader: u32);
    fn glGetShaderiv(shader: u32, pname: u32, result: *mut i32);
    fn glDeleteShader(shader: u32);
    fn glCreateProgram() -> u32;
    fn glAttachShader(program: u32, shader: u32);
    fn glLinkProgram(program: u32);
    fn glGetProgramiv(program: u32, pname: u32, result: *mut i32);
    fn glUseProgram(program: u32);
    fn glGetUniformLocation(program: u32, name: *const c_char) -> i32;
    fn glUniform2f(location: i32, x: f32, y: f32);
    fn glDeleteProgram(program: u32);
    fn glDrawArrays(mode: u32, first: i32, count: i32);
    fn glFinish();
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, data: Egl);
}

fn require(ok: bool, stage: &'static str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(format!("{stage} failed: EGL error {:#x}", unsafe { eglGetError() })) }
}

struct Graphics {
    display: Egl, config: Egl, surface: Egl, context: Egl, program: u32,
    size: (usize, usize), shift_uniform: i32,
}

impl Graphics {
    const fn new() -> Self {
        Self { display: ptr::null_mut(), config: ptr::null_mut(), surface: ptr::null_mut(),
               context: ptr::null_mut(), program: 0, size: (WIDTH, HEIGHT), shift_uniform: -1 }
    }

    unsafe fn compile(kind: u32, source: &'static CStr) -> Result<u32, String> {
        let id = glCreateShader(kind);
        require(id != 0, "glCreateShader")?;
        let source = source.as_ptr();
        glShaderSource(id, 1, &source, ptr::null());
        glCompileShader(id);
        let mut success = 0;
        glGetShaderiv(id, 0x8b81, &mut success);
        if success == 0 {
            glDeleteShader(id);
            return Err("authored GLES3 shader compilation failed".to_string());
        }
        Ok(id)
    }

    unsafe fn make_current(&mut self) -> Result<(), String> {
        require(eglMakeCurrent(self.display, self.surface, self.surface, self.context) != 0, "eglMakeCurrent")?;
        let version = glGetString(0x1f02);
        let renderer = glGetString(0x1f01);
        require(!version.is_null() && !renderer.is_null(), "glGetString")?;
        let version = CStr::from_ptr(version).to_string_lossy();
        let renderer = CStr::from_ptr(renderer).to_string_lossy();
        require(version.starts_with("OpenGL ES 3."), "actual GLES3 context")?;
        require(renderer.to_ascii_lowercase().contains("llvmpipe"), "actual software rasterizer")?;
        eprintln!("GLES version={version}; renderer={renderer}");
        glDisable(0x0bd0); // Disable color dithering so the oracle is exact.
        glViewport(0, 0, self.size.0 as i32, self.size.1 as i32);
        let vert = Self::compile(0x8b31,
            c"#version 300 es\nuniform vec2 shift; void main(){ const vec2 p[3]=vec2[3](vec2(-0.65,-0.62),vec2(0.65,-0.62),vec2(0.0,0.68)); gl_Position=vec4(p[gl_VertexID]+shift,0.0,1.0); }")?;
        let frag = match Self::compile(0x8b30,
            c"#version 300 es\nprecision highp float; out vec4 color; void main(){ color=vec4(208.0,64.0,32.0,255.0)/255.0; }") {
                Ok(v) => v,
                Err(e) => { glDeleteShader(vert); return Err(e); }
            };
        self.program = glCreateProgram();
        require(self.program != 0, "glCreateProgram")?;
        glAttachShader(self.program, vert);
        glAttachShader(self.program, frag);
        glLinkProgram(self.program);
        glDeleteShader(vert);
        glDeleteShader(frag);
        let mut linked = 0;
        glGetProgramiv(self.program, 0x8b82, &mut linked);
        require(linked != 0, "glLinkProgram")?;
        glUseProgram(self.program);
        self.shift_uniform = glGetUniformLocation(self.program, c"shift".as_ptr());
        require(self.shift_uniform >= 0, "triangle shift uniform")?;
        glUniform2f(self.shift_uniform, 0.0, 0.0);
        require(glGetError() == 0, "GLES pipeline setup")
    }

    unsafe fn op(&mut self, code: u32, args: [u32; 5]) -> Result<u32, String> {
        match code {
            1 => {
                self.display = eglGetPlatformDisplay(0x31dd, ptr::null_mut(), ptr::null());
                require(!self.display.is_null(), "EGL_PLATFORM_SURFACELESS_MESA")?;
                return Ok(1);
            }
            2 => {
                let (mut major, mut minor) = (0, 0);
                require(eglInitialize(self.display, &mut major, &mut minor) != 0, "eglInitialize")?;
                require((major, minor) == (1, 5), "MESA EGL 1.5")?;
                require(eglBindAPI(0x30a0) != 0, "eglBindAPI OpenGL ES")?;
                return Ok(0x0105);
            }
            3 => {
                let mut found = 0;
                let attrs = [0x3033, PBUFFER_BIT, 0x3040, ES3_BIT,
                             0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, NONE];
                require(eglChooseConfig(self.display, attrs.as_ptr(), &mut self.config, 1, &mut found) != 0
                        && found == 1 && !self.config.is_null(), "eglChooseConfig")?;
            }
            4 => {
                if args[0] != WIDTH as u32 || args[1] != HEIGHT as u32 {
                    return Err("invalid authored pbuffer dimensions".into());
                }
                let attrs = [0x3057, args[0] as Int, 0x3056, args[1] as Int, NONE];
                self.surface = eglCreatePbufferSurface(self.display, self.config, attrs.as_ptr());
                require(!self.surface.is_null(), "eglCreatePbufferSurface")?;
            }
            5 => {
                let attrs = [0x3098, 3, NONE];
                self.context = eglCreateContext(self.display, self.config, ptr::null_mut(), attrs.as_ptr());
                require(!self.context.is_null(), "eglCreateContext")?;
            }
            6 => self.make_current()?,
            7 => {
                let colors = [args[0], args[1], args[2], args[3]].map(f32::from_bits);
                if colors.iter().any(|x| !(*x >= 0.0 && *x <= 1.0)) {
                    return Err("invalid finite normalized GLES color".into());
                }
                glClearColor(colors[0], colors[1], colors[2], colors[3]);
                require(glGetError() == 0, "glClearColor")?;
            }
            8 => {
                if args[0] != 0x4000 { return Err("unsupported clear mask".into()); }
                glClear(args[0]);
                require(glGetError() == 0, "glClear")?;
            }
            9 => {
                if args[..3] != [4, 0, 3] { return Err("unsupported draw arguments".into()); }
                glDrawArrays(args[0], args[1] as i32, args[2] as i32);
                require(glGetError() == 0, "glDrawArrays")?;
            }
            12 => {
                let (x, y) = (f32::from_bits(args[0]), f32::from_bits(args[1]));
                if !(-0.5..=0.5).contains(&x) || !(-0.5..=0.5).contains(&y) {
                    return Err("invalid finite triangle shift".into());
                }
                glUniform2f(self.shift_uniform, x, y);
                require(glGetError() == 0, "update triangle shift")?;
            }
            13 => {
                if (args[0] as usize, args[1] as usize) != RESIZED || self.size == RESIZED {
                    return Err("invalid authored resize".into());
                }
                let attrs = [0x3057, args[0] as Int, 0x3056, args[1] as Int, NONE];
                let next = eglCreatePbufferSurface(self.display, self.config, attrs.as_ptr());
                require(!next.is_null(), "create replacement pbuffer")?;
                if eglMakeCurrent(self.display, next, next, self.context) == 0 {
                    eglDestroySurface(self.display, next);
                    return Err("could not bind replacement pbuffer to existing context".into());
                }
                let retired = std::mem::replace(&mut self.surface, next);
                require(eglDestroySurface(self.display, retired) != 0, "destroy retired pbuffer")?;
                self.size = RESIZED;
                glViewport(0, 0, self.size.0 as i32, self.size.1 as i32);
                require(glGetError() == 0, "resize viewport")?;
                eprintln!("Replaced 32x24 pbuffer with 40x30 surface on the same EGL context");
            }
            _ => return Err("unsupported graphics operation".into()),
        }
        Ok(1)
    }

    unsafe fn close(&mut self) -> Result<(), String> {
        if self.display.is_null() { return Ok(()); }
        if self.program != 0 {
            glDeleteProgram(self.program);
            self.program = 0;
        }
        let display = std::mem::replace(&mut self.display, ptr::null_mut());
        let context = std::mem::replace(&mut self.context, ptr::null_mut());
        let surface = std::mem::replace(&mut self.surface, ptr::null_mut());
        let a = eglMakeCurrent(display, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        let b = context.is_null() || eglDestroyContext(display, context) != 0;
        let c = surface.is_null() || eglDestroySurface(display, surface) != 0;
        let d = eglTerminate(display);
        require(a != 0 && b && c && d != 0, "explicit EGL teardown")
    }

    unsafe fn present(&self) -> Result<Vec<u8>, String> {
        let (width, height) = self.size;
        let mut frame = vec![0u8; width * height * 4];
        glFinish();
        glReadPixels(0, 0, width as i32, height as i32, 0x1908, 0x1401, frame.as_mut_ptr().cast());
        require(glGetError() == 0, "glReadPixels")?;
        require(eglSwapBuffers(self.display, self.surface) != 0, "eglSwapBuffers")?;
        for y in 0..height / 2 {
            for x in 0..width * 4 {
                frame.swap(y * width * 4 + x, (height - 1 - y) * width * 4 + x);
            }
        }
        Ok(frame)
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        let _ = unsafe { self.close() };
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut in_stream = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut gl = Graphics::new();
    let mut request = [0u8; 24];
    let mode: Vec<_> = std::env::args().skip(1).collect();
    let protocol: &[u32] = match mode.as_slice() {
        [] => &[1,2,3,4,5,6,7,8,9,10,11],
        [arg] if arg == "--interaction" => &[
            1,2,3,4,5,6,   // Create one context and initial surface.
            7,8,12,9,10,  // Resume and first present.
            7,8,12,9,10,  // Touch down.
            7,8,12,9,10,  // Touch move.
            13,7,8,12,9,10, // Resize, preserve context and report new pixel count.
            11,
        ],
        _ => return Err("unknown graphics fixture mode".into()),
    };
    for &expected in protocol {
        in_stream.read_exact(&mut request)?;
        let words: [u32; 6] = std::array::from_fn(|i| u32::from_le_bytes(request[i*4..i*4+4].try_into().unwrap()));
        if words[0] != expected { return Err("out-of-sequence graphics request".into()); }
        let nargs = match expected { 4 | 12 | 13 => 2, 7 => 4, 8 => 1, 9 => 3, _ => 0 };
        if words[1 + nargs..].iter().any(|n| *n != 0) { return Err("unexpected extra operands".into()); }
        if expected == 10 {
            let frame = unsafe { gl.present()? };
            out.write_all(&1u32.to_le_bytes())?;
            out.write_all(&frame)?;
        } else if expected == 11 {
            unsafe { gl.close()? };
            out.write_all(&1u32.to_le_bytes())?;
            eprintln!("EGL context and pbuffer destroyed; display terminated");
        } else {
            let res = unsafe { gl.op(expected, words[1..].try_into().unwrap())? };
            out.write_all(&res.to_le_bytes())?;
        }
        out.flush()?;
    }
    let mut extra = [0u8; 1];
    if in_stream.read(&mut extra)? != 0 { return Err("unexpected trailing commands".into()); }
    Ok(())
}
