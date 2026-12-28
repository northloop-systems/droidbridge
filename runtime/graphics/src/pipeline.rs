use super::{wire::*, *};
use std::collections::BTreeMap;

extern "C" {
    fn glIsShader(id: u32) -> u8;
    fn glIsProgram(id: u32) -> u8;
    fn glDrawArrays(mode: u32, first: i32, count: i32);
    fn glGetShaderInfoLog(id: u32, n: i32, len: *mut i32, out: *mut u8);
    fn glGetProgramInfoLog(id: u32, n: i32, len: *mut i32, out: *mut u8);
    fn glGenBuffers(n: i32, p: *mut u32);
    fn glDeleteBuffers(n: i32, p: *const u32);
    fn glBindBuffer(target: u32, b: u32);
    fn glBufferData(target: u32, size: isize, data: *const u8, usage: u32);
    fn glVertexAttribPointer(i: u32, size: i32, t: u32, norm: u8, stride: i32, p: *const c_void);
    fn glEnableVertexAttribArray(i: u32);
    fn glDisableVertexAttribArray(i: u32);
    fn glDrawElements(mode: u32, n: i32, t: u32, p: *const c_void);
}
const ARRAY: u32 = 0x8892;
const ELEMENT: u32 = 0x8893;
#[derive(Default, Clone, Copy)]
struct Attribute {
    enabled: bool,
    buffer: u32,
    offset: usize,
    width: usize,
    stride: usize,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Shader,
    Program,
    Buffer,
}
use Kind::*;

#[derive(Default)]
pub struct Pipeline {
    // Never recycle a guest identifier, even when Mesa reuses a name.
    next: u32,
    names: BTreeMap<u32, (Kind, u32)>,
    // CPU shadows are keyed by the bound Mesa buffer name.
    buffers: BTreeMap<u32, Vec<u8>>,
    array: u32,
    element: u32,
    attrs: [Attribute; 16],
    current: u32,
}
unsafe fn checked() -> Result<(), u32> {
    let e = glGetError();
    if e == 0 {
        Ok(())
    } else {
        Err(e)
    }
}
impl Pipeline {
    fn name(&self, guest: u32, kind: Kind) -> Result<u32, u32> {
        match self.names.get(&guest) {
            Some(&(actual, name)) if actual == kind => Ok(name),
            Some(_) => Err(OPERATION),
            None if kind == Buffer => Err(OPERATION),
            None => Err(VALUE),
        }
    }
    unsafe fn collect(&mut self) {
        // Attached shaders and a current program survive glDelete until Mesa
        // drops their last reference. Retire their tokens before any new allocation.
        self.names.retain(|_, (kind, name)| match kind {
            Shader => glIsShader(*name) != 0,
            Program => glIsProgram(*name) != 0,
            Buffer => true,
        });
    }
    unsafe fn allocate(&mut self, kind: Kind, t: u32) -> Result<u32, u32> {
        if self.names.len() >= 64 {
            return Err(0x505);
        }
        let id = match kind {
            Shader => {
                if !matches!(t, 0x8b30 | 0x8b31) {
                    return Err(ENUM);
                }
                glCreateShader(t)
            }
            Program => glCreateProgram(),
            Buffer => {
                if self.buffers.len() >= 32 {
                    return Err(0x505);
                }
                let mut id = 0;
                glGenBuffers(1, &mut id);
                checked()?;
                self.buffers.insert(id, Vec::new());
                id
            }
        };
        checked()?;
        if id == 0 {
            return Err(0x505);
        }
        self.next += 1;
        self.names.insert(self.next, (kind, id));
        Ok(self.next)
    }

    fn binding(&mut self, t: u32) -> Result<&mut u32, u32> {
        match t {
            ARRAY => Ok(&mut self.array),
            ELEMENT => Ok(&mut self.element),
            _ => Err(ENUM),
        }
    }
    fn validate(&self, n: usize, ty: u32, offset: usize) -> Result<(), u32> {
        let width = match ty {
            0x1401 => 1,
            0x1403 => 2,
            0x1405 => 4,
            _ => return Err(ENUM),
        };
        if self.current == 0 || offset % width != 0 {
            return Err(OPERATION);
        }
        let data = self.buffers.get(&self.element).ok_or(OPERATION)?;
        let indices = data.get(offset..offset + n * width).ok_or(OPERATION)?;
        let Some(max) = indices
            .chunks_exact(width)
            .map(|chunk| {
                let mut bytes = [0; 4];
                bytes[..width].copy_from_slice(chunk);
                u32::from_le_bytes(bytes) as usize
            })
            .max()
        else {
            return Ok(());
        };
        self.vertices(max)
    }
    fn vertices(&self, max: usize) -> Result<(), u32> {
        for attr in self.attrs.iter().filter(|a| a.enabled) {
            let data = self.buffers.get(&attr.buffer).ok_or(OPERATION)?;
            let available = data
                .len()
                .checked_sub(attr.offset + attr.width)
                .ok_or(OPERATION)?;
            if max > available / attr.stride {
                return Err(OPERATION);
            }
        }
        Ok(())
    }
    unsafe fn execute(
        &mut self,
        op: u32,
        [a, b, c, d]: [u32; 4],
        data: &mut Vec<u8>,
        log: &mut Vec<u8>,
    ) -> Result<u32, u32> {
        let a = match op {
            DELETE_SHADER | DELETE_PROGRAM | USE if a == 0 => 0,
            SOURCE | COMPILE | SHADER_IV | SHADER_LOG | DELETE_SHADER => self.name(a, Shader)?,
            ATTACH | LINK | PROGRAM_IV | PROGRAM_LOG | USE | DELETE_PROGRAM => {
                self.name(a, Program)?
            }
            _ => a,
        };
        let mut result = 0;
        match op {
            COLOR => glClearColor(
                f32::from_bits(a),
                f32::from_bits(b),
                f32::from_bits(c),
                f32::from_bits(d),
            ),
            CLEAR => glClear(a),
            CREATE_SHADER => return self.allocate(Shader, a),
            SOURCE => glShaderSource(a, 1, &data.as_ptr().cast(), &(data.len() as i32)),
            COMPILE => glCompileShader(a),
            DELETE_SHADER => glDeleteShader(a),
            CREATE_PROGRAM => return self.allocate(Program, 0),
            ATTACH => glAttachShader(a, self.name(b, Shader)?),
            LINK => glLinkProgram(a),
            USE => {
                glUseProgram(a);
                checked()?;
                self.current = a
            }
            DELETE_PROGRAM => glDeleteProgram(a),
            SHADER_IV | PROGRAM_IV => {
                // Only scalar queries are safe with a single GLint destination.
                if !matches!(b, 0x8b80 | 0x8b84)
                    && !matches!(
                        (op, b),
                        (SHADER_IV, 0x8b81 | 0x8b4f | 0x8b88)
                            | (
                                PROGRAM_IV,
                                0x8b82 | 0x8b83 | 0x8b85..=0x8b87 | 0x8b89 | 0x8b8a
                            )
                    )
                {
                    return Err(ENUM);
                }
                let mut value = 0;
                if op == SHADER_IV {
                    glGetShaderiv(a, b, &mut value)
                } else {
                    glGetProgramiv(a, b, &mut value)
                }
                // Zero denotes failure so the guest can leave the destination untouched.
                result = value as u32 + 1;
            }
            SHADER_LOG | PROGRAM_LOG => {
                if b as usize > LIMIT {
                    return Err(VALUE);
                }
                log.resize(b as usize, 0);
                let mut n = 0;
                if op == SHADER_LOG {
                    glGetShaderInfoLog(a, b as i32, &mut n, log.as_mut_ptr())
                } else {
                    glGetProgramInfoLog(a, b as i32, &mut n, log.as_mut_ptr())
                }
                log.truncate(n as usize);
                result = n as u32 + 1;
            }
            GEN => return self.allocate(Buffer, 0),
            BIND => {
                self.binding(a)?;
                let b = if b == 0 { 0 } else { self.name(b, Buffer)? };
                glBindBuffer(a, b);
                checked()?;
                *self.binding(a)? = b;
            }
            DATA => {
                let id = *self.binding(a)?;
                if c as usize > LIMIT || (!data.is_empty() && data.len() != c as usize) {
                    return Err(VALUE);
                }
                if id == 0 {
                    return Err(OPERATION);
                }
                data.resize(c as usize, 0);
                glBufferData(a, c as isize, data.as_ptr(), b);
                checked()?;
                self.buffers.insert(id, std::mem::take(data));
            }
            DELETE_BUFFER => {
                if let Ok(id) = self.name(a, Buffer) {
                    self.names.remove(&a);
                    let a = id;
                    self.buffers.remove(&a);
                    glDeleteBuffers(1, &a);
                    if self.array == a {
                        self.array = 0
                    }
                    if self.element == a {
                        self.element = 0
                    }
                    for attr in &mut self.attrs {
                        if attr.buffer == a {
                            attr.buffer = 0
                        }
                    }
                }
            }
            POINTER => {
                let attr = self.attrs.get_mut(a as usize).ok_or(VALUE)?;
                if !(1..=4).contains(&b) || c > i32::MAX as u32 || d as usize > LIMIT {
                    return Err(VALUE);
                }
                if self.array == 0 {
                    return Err(OPERATION);
                }
                glVertexAttribPointer(a, b as i32, 0x1406, 0, c as i32, d as usize as _);
                checked()?;
                let width = b as usize * 4;
                *attr = Attribute {
                    enabled: attr.enabled,
                    buffer: self.array,
                    offset: d as usize,
                    width,
                    stride: if c == 0 { width } else { c as usize },
                };
            }
            ENABLE => {
                let attr = self.attrs.get_mut(a as usize).ok_or(VALUE)?;
                if b == 0 {
                    glDisableVertexAttribArray(a)
                } else {
                    glEnableVertexAttribArray(a)
                }
                checked()?;
                attr.enabled = b != 0;
            }
            ARRAYS => {
                if a > 6 {
                    return Err(ENUM);
                }
                if b > i32::MAX as u32 || c as usize > LIMIT {
                    return Err(VALUE);
                }
                if self.current == 0 {
                    return Err(OPERATION);
                }
                if c != 0 {
                    self.vertices(b as usize + c as usize - 1)?;
                }
                glDrawArrays(a, b as i32, c as i32);
            }
            DRAW => {
                if a > 6 {
                    return Err(ENUM);
                }
                if b > i32::MAX as u32 {
                    return Err(VALUE);
                }
                self.validate(b as usize, c, d as usize)?;
                glDrawElements(a, b as i32, c, d as usize as _);
            }
            _ => return Err(OPERATION),
        }
        checked()?;
        if matches!(op, DELETE_SHADER | DELETE_PROGRAM | USE) {
            self.collect()
        }
        Ok(result)
    }
    pub unsafe fn request(
        &mut self,
        [op, a, b, c, d, n]: [u32; 6],
        input: &mut impl Read,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let operands = match op {
            GEN | CREATE_PROGRAM => 0,
            CREATE_SHADER | SOURCE | COMPILE | DELETE_SHADER | LINK | USE | DELETE_PROGRAM
            | DELETE_BUFFER | CLEAR => 1,
            SHADER_IV | SHADER_LOG | ATTACH | PROGRAM_IV | PROGRAM_LOG | BIND | ENABLE => 2,
            DATA | ARRAYS => 3,
            POINTER | DRAW | COLOR => 4,
            _ => return Err(io::Error::other("unknown GLES opcode")),
        };
        if [a, b, c, d][operands..].iter().any(|&v| v != 0)
            || n as usize > LIMIT
            || (n != 0 && !matches!(op, SOURCE | DATA))
        {
            return Err(io::Error::other("invalid GLES payload"));
        }
        let mut data = vec![0; n as usize];
        input.read_exact(&mut data)?;
        let mut log = Vec::new();
        let (error, value) = match self.execute(op, [a, b, c, d], &mut data, &mut log) {
            Ok(v) => (0u32, v),
            Err(e) => {
                log.clear();
                (e, 0)
            }
        };
        for word in [error, value, log.len() as u32] {
            out.write_all(&word.to_le_bytes())?
        }
        out.write_all(&log)?;
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_range_and_captured_attribute_bounds() {
        let mut p = Pipeline {
            current: 1,
            element: 2,
            ..Default::default()
        };
        p.buffers.insert(2, vec![99, 0, 1, 0, 2, 0]);
        p.buffers.insert(3, vec![0; 60]);
        p.attrs[1] = Attribute {
            enabled: true,
            buffer: 3,
            offset: 8,
            width: 12,
            stride: 20,
        };
        assert_eq!(p.validate(2, 0x1403, 2), Ok(()));
        assert_eq!(p.validate(2, 0x1403, 1), Err(OPERATION));
        assert_eq!(p.validate(3, 0x1403, 2), Err(OPERATION));
        assert_eq!(p.validate(1, 0x1401, 0), Err(OPERATION));
        assert_eq!(p.validate(1, 0x1405, 0), Err(OPERATION));
        p.buffers.insert(3, vec![0; 59]);
        assert_eq!(p.validate(2, 0x1403, 2), Err(OPERATION));
        p.attrs[1].enabled = false;
        assert_eq!(p.validate(2, 0x1403, 2), Ok(()));
    }

    #[test]
    fn malformed_records_fail_before_dispatch() {
        for header in [
            [SOURCE, 1, 0, 0, 0, LIMIT as u32 + 1],
            [COMPILE, 1, 0, 0, 0, 1],
            [GEN, 0, 1, 0, 0, 0],
            [DATA, ARRAY, 0, 4, 0, 4],
        ] {
            let mut reply = Vec::new();
            let mut p = Pipeline::default();
            assert!(unsafe { p.request(header, &mut &[][..], &mut reply) }.is_err());
            assert!(reply.is_empty());
        }
    }
}
