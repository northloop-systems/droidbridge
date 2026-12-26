mod pipeline;
mod wire;
use std::{
    ffi::{c_char, c_void, CStr},
    io::{self, Read, Write},
    ptr,
};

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
    fn eglChooseConfig(
        d: Egl,
        attributes: *const Int,
        config: *mut Egl,
        size: Int,
        found: *mut Int,
    ) -> u32;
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
    fn glDeleteProgram(program: u32);
    fn glFinish();
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, data: Egl);
}

fn require(ok: bool, stage: &'static str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("{stage} failed: EGL error {:#x}", unsafe {
            eglGetError()
        }))
    }
}

struct Graphics {
    display: Egl,
    config: Egl,
    surface: Egl,
    context: Egl,
    pipeline: pipeline::Pipeline,
    size: (usize, usize),
    managed_generation: Option<u32>,
}

impl Graphics {
    fn new(size: (usize, usize), managed_generation: Option<u32>) -> Self {
        Self {
            display: ptr::null_mut(),
            config: ptr::null_mut(),
            surface: ptr::null_mut(),
            context: ptr::null_mut(),
            pipeline: Default::default(),
            size,
            managed_generation,
        }
    }

    unsafe fn make_current(&mut self) -> Result<(), String> {
        require(
            eglMakeCurrent(self.display, self.surface, self.surface, self.context) != 0,
            "eglMakeCurrent",
        )?;
        let version = glGetString(0x1f02);
        let renderer = glGetString(0x1f01);
        require(!version.is_null() && !renderer.is_null(), "glGetString")?;
        let version = CStr::from_ptr(version).to_string_lossy();
        let renderer = CStr::from_ptr(renderer).to_string_lossy();
        require(version.starts_with("OpenGL ES 3."), "actual GLES3 context")?;
        require(
            renderer.to_ascii_lowercase().contains("llvmpipe"),
            "actual software rasterizer",
        )?;
        eprintln!("GLES version={version}; renderer={renderer}");
        glDisable(0x0bd0); // Disable color dithering so the oracle is exact.
        glViewport(0, 0, self.size.0 as i32, self.size.1 as i32);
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
                require(
                    eglInitialize(self.display, &mut major, &mut minor) != 0,
                    "eglInitialize",
                )?;
                require((major, minor) == (1, 5), "MESA EGL 1.5")?;
                require(eglBindAPI(0x30a0) != 0, "eglBindAPI OpenGL ES")?;
                return Ok(0x0105);
            }
            3 => {
                let mut found = 0;
                let attrs = [
                    0x3033,
                    PBUFFER_BIT,
                    0x3040,
                    ES3_BIT,
                    0x3024,
                    8,
                    0x3023,
                    8,
                    0x3022,
                    8,
                    0x3021,
                    8,
                    NONE,
                ];
                require(
                    eglChooseConfig(
                        self.display,
                        attrs.as_ptr(),
                        &mut self.config,
                        1,
                        &mut found,
                    ) != 0
                        && found == 1
                        && !self.config.is_null(),
                    "eglChooseConfig",
                )?;
            }
            4 => {
                if args[0] != self.size.0 as u32 || args[1] != self.size.1 as u32
                    || args[2] != self.managed_generation.unwrap_or(0) {
                    return Err("invalid managed Surface generation or size".into());
                }
                let attrs = [0x3057, args[0] as Int, 0x3056, args[1] as Int, NONE];
                self.surface = eglCreatePbufferSurface(self.display, self.config, attrs.as_ptr());
                require(!self.surface.is_null(), "eglCreatePbufferSurface")?;
            }
            5 => {
                let attrs = [0x3098, 3, NONE];
                self.context =
                    eglCreateContext(self.display, self.config, ptr::null_mut(), attrs.as_ptr());
                require(!self.context.is_null(), "eglCreateContext")?;
            }
            6 => self.make_current()?,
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
                require(
                    eglDestroySurface(self.display, retired) != 0,
                    "destroy retired pbuffer",
                )?;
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
        if self.display.is_null() {
            return Ok(());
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
        glReadPixels(
            0,
            0,
            width as i32,
            height as i32,
            0x1908,
            0x1401,
            frame.as_mut_ptr().cast(),
        );
        require(glGetError() == 0, "glReadPixels")?;
        require(
            eglSwapBuffers(self.display, self.surface) != 0,
            "eglSwapBuffers",
        )?;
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
    let mut request = [0u8; 24];
    let mode: Vec<_> = std::env::args().skip(1).collect();
    let (size, managed_generation) = match mode.as_slice() {
        [mode, generation, width, height] if mode == "--installed-window" => {
            let generation = generation.parse::<u32>()?;
            let width = width.parse::<usize>()?;
            let height = height.parse::<usize>()?;
            if generation == 0 || !(1..=128).contains(&width) || !(1..=128).contains(&height) {
                return Err("invalid trusted installed Surface parameters".into());
            }
            ((width, height), Some(generation))
        }
        _ => ((WIDTH, HEIGHT), None),
    };
    let mut gl = Graphics::new(size, managed_generation);
    let protocol: &[u32] = match mode.as_slice() {
        [] => &[1, 2, 3, 4, 5, 6, 10, 11],
        [mode, _, _, _] if mode == "--installed-window" => &[1, 2, 3, 4, 5, 6, 10, 11],
        [arg] if arg == "--interaction" => &[
            1, 2, 3, 4, 5, 6,  // Create one context and initial surface.
            10, // Resume and first present.
            10, // Touch down.
            10, // Touch move.
            13, 10, // Resize, preserve context and report new pixel count.
            11,
        ],
        _ => return Err("unknown graphics fixture mode".into()),
    };
    let mut commands = 0;
    let mut position = 0;
    let mut installed_frames = 0;
    while position < protocol.len() {
        let expected = protocol[position];
        let words = loop {
            in_stream.read_exact(&mut request)?;
            let words: [u32; 6] = std::array::from_fn(|i| {
                u32::from_le_bytes(request[i * 4..i * 4 + 4].try_into().unwrap())
            });
            if !(wire::CREATE_SHADER..=wire::ARRAYS).contains(&words[0]) {
                break words;
            }
            commands += 1;
            if !matches!(expected, 10 | 11) || commands > 1024 {
                return Err("unexpected GLES command".into());
            }
            unsafe {
                gl.pipeline.request(words, &mut in_stream, &mut out)?;
            }
        };
        // In the installed path only, a single real EGL context and pbuffer
        // can be presented repeatedly before terminal cleanup.
        let expected = if managed_generation.is_some() && expected == 10 && words[0] == 11
            && installed_frames > 0 { 11 } else { expected };
        if words[0] != expected {
            return Err("out-of-sequence graphics request".into());
        }
        let nargs = match expected {
            4 if managed_generation.is_some() => 3,
            4 | 13 => 2,
            _ => 0,
        };
        if words[1 + nargs..].iter().any(|n| *n != 0) {
            return Err("unexpected extra operands".into());
        }
        if expected == 10 {
            if managed_generation.is_some() {
                installed_frames += 1;
                if installed_frames > 3 { return Err("installed frame limit exceeded".into()); }
            }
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
        if managed_generation.is_some() {
            if expected == 11 { break; }
            if expected == 10 { continue; }
        }
        position += 1;
    }
    let mut extra = [0u8; 1];
    if in_stream.read(&mut extra)? != 0 {
        return Err("unexpected trailing commands".into());
    }
    Ok(())
}
