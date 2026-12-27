//! Bounded, validated primitive JNI declaration plan shared by all peers.
//! Signature index = argument category * 4 + return category.
pub const MAX_CLASSES: usize = 32;
pub const MAX_METHODS: usize = 128;
pub const MAX_CALLS: usize = 256;
pub const MAX_PLAN_BYTES: usize = 32768;
pub const OBJECT_ARRAY_VOID: usize = 61;
pub const OBJECT_ARRAY_BOOL: usize = 62;
pub const MAX_OBJECT_ARRAY: usize = 16;
pub const fn object_array_signature(signature: usize) -> bool { matches!(signature, OBJECT_ARRAY_VOID | OBJECT_ARRAY_BOOL) }
pub const APP_REF_VOID: usize = 39;
pub const APP_REF_BOOL: usize = 40;
pub const APP_REFS_2_VOID: usize = 41;
pub const APP_REFS_2_BOOL: usize = 42;
pub const APP_REFS_3_VOID: usize = 43;
pub const APP_REFS_3_BOOL: usize = 44;
pub const fn multi_arity(signature: usize) -> usize {
    match signature { 41 | 42 => 2, 43 | 44 => 3, _ => 0 }
}
pub const CONTEXT_ASSETS: usize = 60;
pub const CONTEXT_DESCRIPTOR: &[u8] = b"(Landroid/content/Context;)I\0";
pub const MAX_DESCRIPTOR: usize = 246;
pub const SIGNATURES: [&[u8]; 39] = [
    b"()V\0", b"()I\0", b"()J\0", b"()Z\0",
    b"(I)V\0", b"(I)I\0", b"(I)J\0", b"(I)Z\0",
    b"(J)V\0", b"(J)I\0", b"(J)J\0", b"(J)Z\0",
    b"(Z)V\0", b"(Z)I\0", b"(Z)J\0", b"(Z)Z\0",
    b"(Ljava/lang/String;)V\0", b"(ILjava/lang/String;J)V\0",
    b"(II)V\0", b"(JJ)V\0", b"(JJZ)V\0", b"(Ljava/lang/Object;)V\0", b"(Landroid/view/Surface;)I\0",
    b"([B)V\0", b"([I)V\0", b"()[B\0", b"()[I\0", b"([B)[B\0", b"([I)[I\0", b"(Landroid/content/res/AssetManager;)I\0", b"()Ljava/lang/String;\0", b"(Ljava/lang/String;)Ljava/lang/String;\0",
    b"(JJJLjava/lang/String;)V\0", b"(JJLjava/lang/String;)V\0", b"(ILjava/lang/String;Ljava/lang/String;J)V\0",
    b"(Landroid/content/res/AssetManager;)V\0", b"(Landroid/view/Surface;)V\0",
    b"(ILandroid/view/Surface;)V\0", b"(ILandroid/view/Surface;)Z\0",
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
    pub reference_class: usize,
    pub extra_reference_classes: [usize; 2],
}
impl Method {
    const EMPTY: Self = Self { name: [0; 65], len: 0, owner: 0, signature: 0, is_static: false, reference_class: NO_OWNER, extra_reference_classes: [NO_OWNER; 2] };
    pub fn bytes(&self) -> &[u8] { &self.name[..self.len] }
    pub fn descriptor<'a>(&self, plan: &Plan, buffer: &'a mut [u8; MAX_DESCRIPTOR]) -> Option<&'a [u8]> {
        if let Some(sig) = SIGNATURES.get(self.signature) { return Some(sig); }
        if self.signature == CONTEXT_ASSETS { return Some(CONTEXT_DESCRIPTOR); }
        let (count, result) = match self.signature {
            APP_REF_VOID | OBJECT_ARRAY_VOID => (1, b'V'), APP_REF_BOOL | OBJECT_ARRAY_BOOL => (1, b'Z'),
            APP_REFS_2_VOID => (2, b'V'), APP_REFS_2_BOOL => (2, b'Z'),
            APP_REFS_3_VOID => (3, b'V'), APP_REFS_3_BOOL => (3, b'Z'),
            _ => return None,
        };
        buffer[0] = b'(';
        let mut end = 1;
        if object_array_signature(self.signature) { buffer[1] = b'['; end += 1; }
        for argument in 0..count {
            let class = self.argument_class(argument);
            let name = if class == STRING_CLASS { b"java/lang/String" } else { plan.classes.get(class)?.bytes() };
            *buffer.get_mut(end)? = b'L';
            end += 1;
            buffer.get_mut(end..end + name.len())?.copy_from_slice(name);
            end += name.len();
            *buffer.get_mut(end)? = b';';
            end += 1;
        }
        buffer.get_mut(end..end + 3)?.copy_from_slice(&[b')', result, 0]);
        Some(&buffer[..end + 3])
    }
    pub fn argument_class(&self, index: usize) -> usize {
        if index == 0 { self.reference_class } else { self.extra_reference_classes[index - 1] }
    }
    pub fn string_argument(&self) -> Option<usize> {
        (0..multi_arity(self.signature)).find(|&i| self.argument_class(i) == STRING_CLASS)
    }
    pub fn string_payload(&self, packet: Call) -> bool {
        self.string_argument().is_some_and(|i| packet.args[i] >= 0)
    }
    pub fn valid_packet(&self, packet: Call, class_count: usize) -> bool {
        let count = multi_arity(self.signature);
        if count != 0 {
            if packet.kind != REF_NONE || packet.owner != NO_OWNER || packet.alias
                || packet.surface_int.is_some()
                || packet.args[count..].iter().any(|&id| id != 0) { return false; }
            if self.string_payload(packet) {
                if packet.utf16 > MAX_UTF16 || packet.utf8 > MAX_UTF8
                    || packet.utf8 < packet.utf16 || packet.utf8 > packet.utf16 * 3 { return false; }
            } else if packet.utf8 != 0 || packet.utf16 != 0 { return false; }
            return packet.args[..count].iter().enumerate().all(|(i, &id)| {
                let class = self.argument_class(i);
                (class < class_count || class == STRING_CLASS) && match id {
                    -1 => true,
                    0 => !self.is_static && class == self.owner,
                    positive if (1..=i as i64 + 1).contains(&positive) => {
                        let source = positive as usize - 1;
                        packet.args[source] == positive && self.argument_class(source) == class
                    }
                    _ => false,
                }
            });
        }
        packet.valid(self.signature, class_count)
            && (!packet.alias || !self.is_static && packet.owner == self.owner)
            && (self.reference_class == NO_OWNER || packet.kind == REF_NULL
                || packet.owner == self.reference_class)
    }
}

pub fn object_array_ids(method: &Method, packet: Call, hex: &[u8], output: &mut [u8; MAX_OBJECT_ARRAY]) -> Option<()> {
    if !object_array_signature(method.signature) || packet.kind != REF_OBJECT_ARRAY { return None; }
    let count = usize::try_from(packet.args[0]).ok()?;
    if count > MAX_OBJECT_ARRAY || hex.len() != count*2 { return None; }
    for (i, pair) in hex.chunks_exact(2).enumerate() {
        let id = hex_byte(pair)?;
        let valid = match id {
            0 => true,
            1 => !method.is_static && method.reference_class == method.owner,
            id if usize::from(id) <= i + 2 => {
                let first = usize::from(id) - 2;
                first == i || output[first] == id
            }
            _ => false,
        };
        if !valid { return None; }
        output[i] = id;
    }
    Some(())
}

fn app_reference_names(descriptor: &[u8]) -> Option<([&[u8]; 3], usize)> {
    let payload = descriptor.strip_prefix(b"(")?;
    let (payload, array) = if let Some(args) = payload.strip_prefix(b"[") { (args, true) } else { (payload, false) };
    let (mut args, boolean) = if let Some(args) = payload.strip_suffix(b")V") {
        (args, false)
    } else { (payload.strip_suffix(b")Z")?, true) };
    let mut names = [&b""[..]; 3];
    let mut count = 0;
    while !args.is_empty() {
        let class = args.strip_prefix(b"L")?;
        let end = class.iter().position(|&b| b == b';')?;
        let name = &class[..end];
        if name != b"java/lang/String" && (!super::valid_class(name) || !name.contains(&b'/')
            || [b"java/".as_slice(), b"javax/", b"jdk/", b"sun/", b"com/sun/", b"android/", b"ddb/"]
                .iter().any(|prefix| name.starts_with(prefix))) { return None; }
        *names.get_mut(count)? = name;
        count += 1;
        args = &class[end + 1..];
    }
    let strings = names.iter().filter(|&&name| name == b"java/lang/String").count();
    if strings > 1 || strings == 1 && count < 2 { return None; }
    if array {
        if count != 1 || strings != 0 { return None; }
        return Some((names, if boolean { OBJECT_ARRAY_BOOL } else { OBJECT_ARRAY_VOID }));
    }
    let signature = match (count, boolean) {
        (1, false) => APP_REF_VOID, (1, true) => APP_REF_BOOL,
        (2, false) => APP_REFS_2_VOID, (2, true) => APP_REFS_2_BOOL,
        (3, false) => APP_REFS_3_VOID, (3, true) => APP_REFS_3_BOOL,
        _ => return None,
    };
    Some((names, signature))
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
pub fn surface_signature(signature: usize) -> bool { matches!(signature, 22 | 36..=38) }
pub fn asset_signature(signature: usize) -> bool { matches!(signature, 29 | 35 | CONTEXT_ASSETS) }
pub fn surface_int_signature(signature: usize) -> bool { matches!(signature, 37 | 38) }

pub fn result_valid(signature: usize, value: i64) -> bool {
    if matches!(signature, 38 | APP_REF_BOOL | APP_REFS_2_BOOL | APP_REFS_3_BOOL | OBJECT_ARRAY_BOOL) { return value == 0 || value == 1; }
    if matches!(signature, 22 | 29 | CONTEXT_ASSETS) { return i32::try_from(value).is_ok(); }
    if signature >= 16 { return (signature < SIGNATURES.len() || matches!(signature, APP_REF_VOID | APP_REFS_2_VOID | APP_REFS_3_VOID | OBJECT_ARRAY_VOID)) && value == 0; }
    match signature % 4 {
        0 => value == 0,
        1 => i32::try_from(value).is_ok(),
        2 => true,
        3 => value == 0 || value == 1,
        _ => false,
    }
}

pub const MAX_UTF16: usize = 2048;
pub const MAX_UTF8: usize = MAX_UTF16 * 3;
pub const MAX_HEX: usize = MAX_UTF8 * 2;
pub const REF_NONE: usize = 0;
pub const REF_NULL: usize = 1;
pub const REF_STRING: usize = 2;
pub const REF_OBJECT: usize = 3;
pub const REF_SURFACE: usize = 4;
pub const REF_BYTE_ARRAY: usize = 5;
pub const REF_INT_ARRAY: usize = 6;
pub const REF_ASSET: usize = 7;
pub const REF_CONTEXT: usize = 8;
pub const REF_OBJECT_ARRAY: usize = 9;
pub const MAX_ARRAY_VALUES: usize = 4096;
pub const MAX_ARRAY_HEX: usize = 8192;
pub const NO_OWNER: usize = MAX_CLASSES;
pub const STRING_CLASS: usize = MAX_CLASSES + 1;

#[derive(Clone, Copy)]
pub struct Call {
    pub args: [i64; 3],
    pub kind: usize,
    pub owner: usize,
    pub alias: bool,
    pub utf16: usize,
    pub utf8: usize,
    // Only int+Surface descriptors carry this separate application int.
    // args remains the trusted managed Surface geometry, never app input.
    pub surface_int: Option<i32>,
}

impl Call {
    pub const fn primitives(args: [i64; 3]) -> Self {
        Self { args, kind: REF_NONE, owner: NO_OWNER, alias: false, utf16: 0, utf8: 0, surface_int: None }
    }

    pub fn parse<'a>(mut fields: impl Iterator<Item = &'a [u8]>) -> Option<Self> {
        let args = [integer(fields.next()?)?, integer(fields.next()?)?, integer(fields.next()?)?];
        let kind = index(fields.next()?)?;
        let owner = index(fields.next()?)?;
        let alias = match fields.next()? { b"0" => false, b"1" => true, _ => return None };
        let utf16 = index(fields.next()?)?;
        let utf8 = index(fields.next()?)?;
        let surface_int = match fields.next() {
            Some(value) => Some(i32::try_from(integer(value)?).ok()?),
            None => None,
        };
        if fields.next().is_some() { return None; }
        Some(Self { args, kind, owner, alias, utf16, utf8, surface_int })
    }

    pub fn valid(self, signature: usize, class_count: usize) -> bool {
        if self.surface_int.is_some() != surface_int_signature(signature) { return false; }
        let [a,b,c] = self.args;
        let no_ref = self.kind == REF_NONE && self.owner == NO_OWNER && !self.alias
            && self.utf16 == 0 && self.utf8 == 0;
        let nullable = self.kind == REF_NULL && self.owner == NO_OWNER && !self.alias
            && self.utf16 == 0 && self.utf8 == 0;
        let string = nullable || (self.kind == REF_STRING && self.owner == NO_OWNER && !self.alias
            && self.utf16 <= MAX_UTF16 && self.utf8 <= MAX_UTF8
            && self.utf8 >= self.utf16 && self.utf8 <= self.utf16 * 3);
        let object = nullable || (self.kind == REF_OBJECT && self.owner < class_count
            && self.utf16 == 0 && self.utf8 == 0);
        match signature {
            0..=15 => no_ref && b == 0 && c == 0 && input_valid(signature, a),
            16 => string && a == 0 && b == 0 && c == 0,
            17 => string && i32::try_from(a).is_ok() && c == 0,
            18 => no_ref && i32::try_from(a).is_ok() && i32::try_from(b).is_ok() && c == 0,
            19 => no_ref && c == 0,
            20 => no_ref && (c == 0 || c == 1),
            21 | APP_REF_VOID | APP_REF_BOOL => object && a == 0 && b == 0 && c == 0,
            22 | 36..=38 => self.kind == REF_SURFACE && self.owner == NO_OWNER && !self.alias
                && self.utf16 == 0 && self.utf8 == 0 && (1..=i32::MAX as i64).contains(&a)
                && (1..=128).contains(&b) && (1..=128).contains(&c),
            23 | 24 | 27 | 28 => {
                let (input, _) = array_signature(signature).unwrap_or((0, 0));
                (nullable && a == 0 && b == 0 && c == 0) ||
                    (self.kind == input && self.owner == NO_OWNER && !self.alias
                     && self.utf16 == 0 && self.utf8 == 0 && b == 0 && c == 0
                     && usize::try_from(a).ok().and_then(|n| array_hex_len(input, n)).is_some())
            },
            25 | 26 => no_ref && a == 0 && b == 0 && c == 0,
            OBJECT_ARRAY_VOID | OBJECT_ARRAY_BOOL => (nullable && a == 0 && b == 0 && c == 0)
                || (self.kind == REF_OBJECT_ARRAY && self.owner < class_count && !self.alias
                    && self.utf16 == 0 && self.utf8 == 0
                    && (0..=MAX_OBJECT_ARRAY as i64).contains(&a) && b == 0 && c == 0),
            CONTEXT_ASSETS => self.kind == REF_CONTEXT
                && (self.owner < class_count || self.owner == NO_OWNER)
                && self.utf16 == 0 && self.utf8 == 0 && a == 0 && b == 0 && c == 0,
            29 | 35 => self.kind == REF_ASSET && self.owner == NO_OWNER && !self.alias
                && self.utf16 == 0 && self.utf8 == 0 && a == 0 && b == 0 && c == 0,
            30 => no_ref && a == 0 && b == 0 && c == 0,
            31 => string && a == 0 && b == 0 && c == 0,
            32 => string,
            33 => string && c == 0,
            34 => string && i32::try_from(a).is_ok() && c == 0,
            _ => false,
        }
    }
}

/// Metadata of the separately scoped second String in descriptor 34.
#[derive(Clone, Copy)]
pub struct SecondString {
    pub kind: usize,
    pub alias: bool,
    pub utf16: usize,
    pub utf8: usize,
}

impl SecondString {
    pub const fn absent() -> Self { Self { kind: REF_NULL, alias: false, utf16: 0, utf8: 0 } }
    pub fn parse<'a>(mut fields: impl Iterator<Item=&'a [u8]>) -> Option<Self> {
        let kind = index(fields.next()?)?;
        let alias = match fields.next()? { b"0" => false, b"1" => true, _ => return None };
        let utf16 = index(fields.next()?)?;
        let utf8 = index(fields.next()?)?;
        fields.next().is_none().then_some(Self { kind, alias, utf16, utf8 })
    }
    pub fn valid(self, first: Call) -> bool {
        match self.kind {
            REF_NULL => !self.alias && self.utf16 == 0 && self.utf8 == 0,
            REF_STRING => self.utf16 <= MAX_UTF16 && self.utf8 <= MAX_UTF8
                && self.utf8 >= self.utf16 && self.utf8 <= self.utf16 * 3
                && (!self.alias || first.kind == REF_STRING && first.utf16 == self.utf16 && first.utf8 == self.utf8),
            _ => false,
        }
    }
}

pub const MAX_CALLBACK_METHODS: usize = 8;
pub const MAX_CALLBACK_CONTROLS: usize = 32;
pub const MAX_CALLBACK_NAME: usize = 48;
pub const CALLBACK_SIGNATURES: [&[u8]; 4] = [b"()V\0", b"()I\0", b"(I)V\0", b"(I)I\0"];

pub fn primitive_signature(signature: usize) -> bool { signature < 16 || matches!(signature, 18..=20) }
pub fn callback_value_valid(kind: usize, value: i64, result: bool) -> bool {
    if kind >= CALLBACK_SIGNATURES.len() { return false; }
    let has_int = if result { kind % 2 == 1 } else { kind >= 2 };
    if has_int { i32::try_from(value).is_ok() } else { value == 0 }
}

pub enum CallbackRequest<'a> {
    Lookup { slot: usize, kind: usize, name: &'a [u8] },
    Invoke { slot: usize, kind: usize, value: i32 },
}
impl<'a> CallbackRequest<'a> {
    pub fn parse(line: &'a [u8]) -> Option<Self> {
        let mut fields = line.split(|&b| b == b' ');
        let command = fields.next()?;
        let slot = index(fields.next()?)?;
        let kind = index(fields.next()?)?;
        if slot >= MAX_CALLBACK_METHODS || kind >= CALLBACK_SIGNATURES.len() { return None; }
        let argument = fields.next()?;
        if fields.next().is_some() { return None; }
        match command {
            b"CALLBACK_LOOKUP" if argument.len() <= MAX_CALLBACK_NAME && super::valid_identifier(argument) =>
                Some(Self::Lookup { slot, kind, name: argument }),
            b"CALLBACK_INVOKE" => {
                let value = integer(argument)?;
                callback_value_valid(kind, value, false).then_some(Self::Invoke { slot, kind, value: value as i32 })
            }
            _ => None,
        }
    }
}

/// Zero denotes no input/output array in this bounded JNI profile.
pub fn array_signature(signature: usize) -> Option<(usize, usize)> {
    Some(match signature {
        23 => (REF_BYTE_ARRAY, 0), 24 => (REF_INT_ARRAY, 0),
        25 => (0, REF_BYTE_ARRAY), 26 => (0, REF_INT_ARRAY),
        27 => (REF_BYTE_ARRAY, REF_BYTE_ARRAY), 28 => (REF_INT_ARRAY, REF_INT_ARRAY),
        _ => return None,
    })
}

pub fn array_hex_len(kind: usize, length: usize) -> Option<usize> {
    match kind {
        REF_BYTE_ARRAY if length <= MAX_ARRAY_VALUES => Some(length * 2),
        REF_INT_ARRAY if length <= MAX_ARRAY_VALUES / 4 => Some(length * 8),
        _ => None,
    }
}

pub const ARRAY_VOID: usize = 0;
pub const ARRAY_NULL: usize = 1;
pub const ARRAY_INPUT: usize = 2;
pub const ARRAY_NEW_BYTE: usize = 3;
pub const ARRAY_NEW_INT: usize = 4;

#[derive(Clone, Copy)]
pub struct ArrayReceipt {
    pub kind: usize,
    pub result_len: usize,
    pub input_len: usize,
}

impl ArrayReceipt {
    pub fn parse<'a>(mut fields: impl Iterator<Item=&'a [u8]>) -> Option<Self> {
        let result = Self { kind: index(fields.next()?)?, result_len: index(fields.next()?)?, input_len: index(fields.next()?)? };
        fields.next().is_none().then_some(result)
    }
    pub fn valid(self, signature: usize, packet: Call) -> bool {
        let Some((input, output)) = array_signature(signature) else { return false; };
        let length = if packet.kind == input && input != 0 { packet.args[0] as usize } else { 0 };
        if self.input_len != length { return false; }
        match self.kind {
            ARRAY_VOID => output == 0 && self.result_len == 0,
            ARRAY_NULL => output != 0 && self.result_len == 0,
            ARRAY_INPUT => output != 0 && packet.kind == input && input == output && self.result_len == length,
            ARRAY_NEW_BYTE => output == REF_BYTE_ARRAY && array_hex_len(output, self.result_len).is_some(),
            ARRAY_NEW_INT => output == REF_INT_ARRAY && array_hex_len(output, self.result_len).is_some(),
            _ => false,
        }
    }
}

pub fn array_value(kind: usize, bytes: &[u8]) -> Option<i32> {
    match kind {
        REF_BYTE_ARRAY => Some(i32::from(hex_byte(bytes)? as i8)),
        REF_INT_ARRAY if bytes.len() == 8 => {
            let mut raw = [0u8; 4];
            for (i, pair) in bytes.chunks_exact(2).enumerate() { raw[i] = hex_byte(pair)?; }
            Some(i32::from_be_bytes(raw))
        }
        _ => None,
    }
}

pub const STRING_NULL: usize = 1;
pub const STRING_INPUT: usize = 2;
pub const STRING_NEW_UTF16: usize = 3;
pub const STRING_NEW_UTF8: usize = 4;

#[derive(Clone, Copy)]
pub struct StringReceipt {
    pub kind: usize,
    pub utf16: usize,
    pub utf8: usize,
}
impl StringReceipt {
    pub fn parse<'a>(mut fields: impl Iterator<Item=&'a [u8]>) -> Option<Self> {
        let result = Self { kind: index(fields.next()?)?, utf16: index(fields.next()?)?, utf8: index(fields.next()?)? };
        fields.next().is_none().then_some(result)
    }
    pub fn valid(self, signature: usize, packet: Call) -> bool {
        if !matches!(signature, 30 | 31) || self.utf16 > MAX_UTF16 || self.utf8 > MAX_UTF8 {
            return false;
        }
        match self.kind {
            STRING_NULL => self.utf16 == 0 && self.utf8 == 0,
            STRING_INPUT => signature == 31 && packet.kind == REF_STRING
                && self.utf16 == packet.utf16 && self.utf8 == packet.utf8,
            STRING_NEW_UTF16 | STRING_NEW_UTF8 => self.utf8 >= self.utf16 && self.utf8 <= self.utf16 * 3,
            _ => false,
        }
    }
}

/// JNI modified UTF-8 encodes UTF-16 code units, including unpaired
/// surrogate halves and U+0000 (C0 80), not Unicode scalar UTF-8.
pub fn encode_mutf8(units: &[u16], out: &mut [u8]) -> Option<usize> {
    let mut pos = 0;
    for &unit in units {
        let mut bytes = [0u8; 3];
        let n = match unit {
            1..=0x7f => { bytes[0] = unit as u8; 1 },
            0..=0x7ff => { bytes[0] = 0xc0 | (unit >> 6) as u8; bytes[1] = 0x80 | (unit & 63) as u8; 2 },
            _ => { bytes[0] = 0xe0 | (unit >> 12) as u8; bytes[1] = 0x80 | ((unit >> 6) & 63) as u8;
                bytes[2] = 0x80 | (unit & 63) as u8; 3 },
        };
        out.get_mut(pos..pos+n)?.copy_from_slice(&bytes[..n]);
        pos += n;
    }
    Some(pos)
}

pub fn decode_mutf8(bytes: &[u8], out: &mut [u16]) -> Option<usize> {
    let mut pos = 0;
    let mut count = 0;
    while pos < bytes.len() {
        let lead = bytes[pos];
        let rest = |offset: usize| {
            let byte = *bytes.get(pos + offset)?;
            (byte & 0xc0 == 0x80).then_some(u16::from(byte & 63))
        };
        let (unit, n) = match lead {
            1..=0x7f => (u16::from(lead), 1),
            0xc0 if bytes.get(pos+1) == Some(&0x80) => (0, 2),
            0xc2..=0xdf => ((u16::from(lead & 31) << 6) | rest(1)?, 2),
            0xe0..=0xef => {
                let unit = (u16::from(lead & 15) << 12) | (rest(1)? << 6) | rest(2)?;
                if unit < 0x800 { return None; }
                (unit, 3)
            },
            _ => return None,
        };
        *out.get_mut(count)? = unit;
        count += 1;
        pos += n;
    }
    Some(count)
}

pub fn representations_match(units: &[u16], bytes: &[u8]) -> bool {
    if units.len() > MAX_UTF16 || bytes.len() > MAX_UTF8 { return false; }
    let mut encoded = [0u8; MAX_UTF8];
    matches!(encode_mutf8(units, &mut encoded), Some(n) if &encoded[..n] == bytes)
}

pub fn hex_value(byte: u8) -> Option<u8> {
    match byte { b'0'..=b'9' => Some(byte-b'0'), b'a'..=b'f' => Some(byte-b'a'+10), _ => None }
}
pub fn hex_byte(pair: &[u8]) -> Option<u8> {
    if pair.len() != 2 { return None; }
    Some(hex_value(pair[0])? << 4 | hex_value(pair[1])?)
}

impl Plan {
    /// Canonical wire plan: counts line, class lines, method lines.
    /// All actual class references must already be admitted by the host.
    pub fn read(mut line: impl FnMut(&mut [u8]) -> Option<usize>) -> Option<Self> {
        let mut buf = [0u8; 384];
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
            let (signature, classes) = if let Some(signature) = SIGNATURES.iter().position(|s| &s[..s.len()-1] == sig) {
                (signature, [NO_OWNER; 3])
            } else if sig == &CONTEXT_DESCRIPTOR[..CONTEXT_DESCRIPTOR.len()-1] {
                (CONTEXT_ASSETS, [NO_OWNER; 3])
            } else {
                let (names, signature) = app_reference_names(sig)?;
                let mut classes = [NO_OWNER; 3];
                for (slot, name) in classes.iter_mut().zip(names) {
                    if !name.is_empty() {
                        *slot = if name == b"java/lang/String" { STRING_CLASS } else { plan.classes[..class_count].iter().position(|class| class.bytes() == name)? };
                    }
                }
                (signature, classes)
            };
            let [reference_class, first_extra, second_extra] = classes;
            let extra_reference_classes = [first_extra, second_extra];
            if owner >= class_count || !super::valid_identifier(name) || sig.len() >= MAX_DESCRIPTOR
                || fields.next().is_some()
                || plan.methods[..slot].iter().any(|m| m.owner == owner && m.signature == signature
                    && m.reference_class == reference_class && m.extra_reference_classes == extra_reference_classes
                    && m.bytes() == name) { return None; }
            let method = &mut plan.methods[slot];
            method.name[..name.len()].copy_from_slice(name);
            method.len = name.len();
            method.owner = owner;
            method.signature = signature;
            method.is_static = is_static;
            method.reference_class = reference_class;
            method.extra_reference_classes = extra_reference_classes;
        }
        if (0..class_count).any(|owner| !plan.methods[..method_count].iter()
            .any(|m| m.owner == owner || m.reference_class == owner || m.extra_reference_classes.contains(&owner))) { return None; }
        Some(plan)
    }
}
