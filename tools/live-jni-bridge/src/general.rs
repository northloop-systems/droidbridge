//! Bounded, validated primitive JNI declaration plan shared by all peers.
//! Signature index = argument category * 4 + return category.
pub const MAX_CLASSES: usize = 32;
pub const MAX_METHODS: usize = 128;
pub const MAX_CALLS: usize = 256;
pub const MAX_PLAN_BYTES: usize = 32768;
pub const SIGNATURES: [&[u8]; 16] = [
    b"()V\0", b"()I\0", b"()J\0", b"()Z\0",
    b"(I)V\0", b"(I)I\0", b"(I)J\0", b"(I)Z\0",
    b"(J)V\0", b"(J)I\0", b"(J)J\0", b"(J)Z\0",
    b"(Z)V\0", b"(Z)I\0", b"(Z)J\0", b"(Z)Z\0",
];

#[derive(Clone, Copy)]
pub struct Class {
    pub name: [u8; 241],
    pub len: usize,
}
impl Class {
    const EMPTY: Self = Self { name: [0; 241], len: 0 };
    pub fn bytes(&self) -> &[u8] { &self.name[..self.len] }
}

#[derive(Clone, Copy)]
pub struct Method {
    pub name: [u8; 65],
    pub len: usize,
    pub owner: usize,
    pub signature: usize,
    pub is_static: bool,
}
impl Method {
    const EMPTY: Self = Self { name: [0; 65], len: 0, owner: 0, signature: 0, is_static: false };
    pub fn bytes(&self) -> &[u8] { &self.name[..self.len] }
}

pub struct Plan {
    pub classes: [Class; MAX_CLASSES],
    pub methods: [Method; MAX_METHODS],
    pub class_count: usize,
    pub method_count: usize,
}

pub fn integer(bytes: &[u8]) -> Option<i64> {
    core::str::from_utf8(bytes).ok()?.parse().ok()
}
pub fn index(bytes: &[u8]) -> Option<usize> { usize::try_from(integer(bytes)?).ok() }
pub fn input_valid(signature: usize, value: i64) -> bool {
    match signature / 4 {
        0 => value == 0,
        1 => i32::try_from(value).is_ok(),
        2 => true,
        3 => value == 0 || value == 1,
        _ => false,
    }
}
pub fn result_valid(signature: usize, value: i64) -> bool {
    match signature % 4 {
        0 => value == 0,
        1 => i32::try_from(value).is_ok(),
        2 => true,
        3 => value == 0 || value == 1,
        _ => false,
    }
}

impl Plan {
    /// Canonical wire plan: counts line, class lines, method lines.
    /// All actual class references must already be admitted by the host.
    pub fn read(mut line: impl FnMut(&mut [u8]) -> Option<usize>) -> Option<Self> {
        let mut buf = [0u8; 256];
        let length = line(&mut buf)?;
        let mut header = buf.get(..length)?.split(|&b| b == b' ');
        let class_count = index(header.next()?)?;
        let method_count = index(header.next()?)?;
        if header.next().is_some() || !(1..=MAX_CLASSES).contains(&class_count)
            || !(1..=MAX_METHODS).contains(&method_count) { return None; }
        let mut plan = Self { classes: [Class::EMPTY; MAX_CLASSES], methods: [Method::EMPTY; MAX_METHODS], class_count, method_count };
        for slot in 0..class_count {
            let length = line(&mut buf)?;
            let name = buf.get(..length)?;
            if !super::valid_class(name) || plan.classes[..slot].iter().any(|c| c.bytes() == name) { return None; }
            plan.classes[slot].name[..length].copy_from_slice(name);
            plan.classes[slot].len = length;
        }
        for slot in 0..method_count {
            let length = line(&mut buf)?;
            let mut fields = buf.get(..length)?.split(|&b| b == b' ');
            let owner = index(fields.next()?)?;
            let is_static = match fields.next()? { b"S" => true, b"I" => false, _ => return None };
            let name = fields.next()?;
            let sig = fields.next()?;
            let signature = SIGNATURES.iter().position(|s| &s[..s.len()-1] == sig)?;
            if owner >= class_count || !super::valid_identifier(name) || fields.next().is_some()
                || plan.methods[..slot].iter().any(|m| m.owner == owner && m.signature == signature && m.bytes() == name) {
                return None;
            }
            let method = &mut plan.methods[slot];
            method.name[..name.len()].copy_from_slice(name);
            method.len = name.len();
            method.owner = owner;
            method.signature = signature;
            method.is_static = is_static;
        }
        if (0..class_count).any(|owner| !plan.methods[..method_count].iter().any(|m| m.owner == owner)) { return None; }
        Some(plan)
    }
}
