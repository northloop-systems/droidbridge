//! A small Android app made from nothing, for the tests.
use std::{collections::BTreeMap, io::{Cursor, Write}};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        let method = if name.ends_with(".png") { CompressionMethod::Stored } else { CompressionMethod::Deflated };
        out.start_file(*name, SimpleFileOptions::default().compression_method(method)).unwrap();
        out.write_all(data).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// A class that calls OWNER.loadLibrary(String).
pub fn class(owner: &str) -> Vec<u8> {
    // The long comes first, since it takes two places.
    let mut out = b"\xca\xfe\xba\xbe\0\0\x004\0\x09\x05ABCDEFGH".to_vec();
    for text in [owner, "loadLibrary", "(Ljava/lang/String;)V"] { out.push(1); out.extend((text.len() as u16).to_be_bytes()); out.extend(text.as_bytes()); }
    out.extend([7, 0, 3, 12, 0, 4, 0, 5, 10, 0, 6, 0, 7]);
    out.extend(b"BODY");
    out
}

#[derive(Default)]
struct Pool { strings: Vec<String>, types: Vec<usize>, protos: Vec<(usize, Vec<usize>)>, methods: Vec<(usize, usize, usize)> }
fn index<T: PartialEq>(list: &mut Vec<T>, value: T) -> usize { list.iter().position(|v| *v == value).unwrap_or_else(|| { list.push(value); list.len() - 1 }) }
impl Pool {
    fn string(&mut self, text: &str) -> usize { index(&mut self.strings, text.into()) }
    fn kind(&mut self, name: &str) -> usize { let s = self.string(name); index(&mut self.types, s) }
    fn proto(&mut self, signature: &str) -> usize {
        let (list, result) = signature[1..].split_once(')').unwrap();
        let (mut kinds, mut rest) = (Vec::new(), list);
        while !rest.is_empty() {
            let base = rest.trim_start_matches('[');
            let end = rest.len() - base.len() + if base.starts_with('L') { base.find(';').unwrap() + 1 } else { 1 };
            kinds.push(self.kind(&rest[..end]));
            rest = &rest[end..];
        }
        let result = self.kind(result);
        index(&mut self.protos, (result, kinds))
    }
}
fn uleb(mut value: usize, out: &mut Vec<u8>) {
    while value > 127 { out.push(value as u8 | 128); value >>= 7; }
    out.push(value as u8);
}

/// A method: its name, signature and access flags.
pub type Method<'a> = (&'a str, &'a str, usize);
pub const NATIVE: usize = 0x101;
pub const STATIC: usize = 0x109;

/// A DEX file with these classes.
pub fn dex(classes: &[(&str, &[Method])]) -> Vec<u8> {
    let mut pool = Pool::default();
    let mut defined = Vec::new();
    for (name, methods) in classes {
        let owner = pool.kind(&format!("L{name};"));
        let first = pool.methods.len();
        for (name, signature, _) in *methods { let m = (owner, pool.proto(signature), pool.string(name)); pool.methods.push(m); }
        defined.push((owner, first, *methods));
    }
    let strings = 112;
    let types = strings + 4 * pool.strings.len();
    let protos = types + 4 * pool.types.len();
    let methods = protos + 12 * pool.protos.len();
    let classes = methods + 8 * pool.methods.len();
    let data = classes + 32 * defined.len();
    let (mut head, mut body) = (vec![0; data], Vec::new());
    let put = |out: &mut Vec<u8>, at: usize, value: usize| out[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
    for (i, (result, kinds)) in pool.protos.iter().enumerate() {
        put(&mut head, protos + 12 * i + 4, *result);
        if kinds.is_empty() { continue; }
        put(&mut head, protos + 12 * i + 8, data + body.len());
        body.extend((kinds.len() as u32).to_le_bytes());
        for k in kinds { body.extend((*k as u16).to_le_bytes()); }
        if kinds.len() % 2 == 1 { body.extend([0; 2]); }
    }
    for (i, text) in pool.strings.iter().enumerate() {
        put(&mut head, strings + 4 * i, data + body.len());
        uleb(text.len(), &mut body);
        body.extend(text.as_bytes());
        body.push(0);
    }
    for (i, s) in pool.types.iter().enumerate() { put(&mut head, types + 4 * i, *s); }
    for (i, (owner, proto, name)) in pool.methods.iter().enumerate() {
        put(&mut head, methods + 8 * i, owner | proto << 16);
        put(&mut head, methods + 8 * i + 4, *name);
    }
    for (i, (owner, first, list)) in defined.iter().enumerate() {
        put(&mut head, classes + 32 * i, *owner);
        if list.is_empty() { continue; }
        put(&mut head, classes + 32 * i + 24, data + body.len());
        // No fields, the constructor-like methods, no others.
        for count in [0, 0, list.len(), 0] { uleb(count, &mut body); }
        for (n, (_, _, flags)) in list.iter().enumerate() { uleb(if n == 0 { *first } else { 1 }, &mut body); uleb(*flags, &mut body); uleb(0, &mut body); }
    }
    head[..8].copy_from_slice(b"dex\n035\0");
    let size = head.len() + body.len();
    for (at, value) in [(32, size), (36, 112), (40, 0x12345678), (56, pool.strings.len()), (60, strings), (64, pool.types.len()), (68, types), (72, pool.protos.len()), (76, protos),
        (88, pool.methods.len()), (92, methods), (96, defined.len()), (100, classes)] { put(&mut head, at, value); }
    head.extend(body);
    head
}

/// The start of a native library.
pub fn elf(machine: u16) -> Vec<u8> {
    let mut bytes = vec![0; 64];
    bytes[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    bytes[16] = 3;
    bytes[18..20].copy_from_slice(&machine.to_le_bytes());
    bytes[20] = 1;
    bytes
}

/// One APK of an app, as changes to a good one.
#[derive(Clone)]
pub struct Apk { pub files: BTreeMap<String, Vec<u8>> }
impl Apk {
    pub fn part(split: Option<&str>) -> Self {
        let android = "http://schemas.android.com/apk/res/android";
        let mut dump = format!("E: manifest (line=2)\n  A: {android}:versionCode(0x0101021b)=7\n  A: package=\"org.example.app\" (Raw: \"org.example.app\")\n");
        match split {
            Some(split) => dump += &format!("  A: split=\"{split}\" (Raw: \"{split}\")\n"),
            None => dump += &format!("  A: {android}:versionName(0x0101021c)=\"1.2\" (Raw: \"1.2\")\n"),
        }
        let files = [("AndroidManifest.xml", b"manifest".to_vec()), ("dump", dump.into_bytes()), ("signer", "a".repeat(64).into_bytes())];
        Self { files: files.into_iter().map(|(n, d)| (n.into(), d)).collect() }
    }
    /// The base APK of a Unity app.
    pub fn base() -> Self {
        let player = "com/unity3d/player/UnityPlayer";
        let dex = dex(&[(player, &[("nativeRender", "()Z", NATIVE), ("nativePause", "()Z", NATIVE), ("quit", "()V", 1)]), ("org/example/Plain", &[]),
            ("com/unity3d/player/NativeLoader", &[("load", "(Ljava/lang/String;)Z", STATIC)])]);
        let names = [format!("{player}.class"), "org/example/Plain.class".into(), "com/unity3d/player/NativeLoader.class".into()];
        let jar = zip(&[(&names[0], &class("java/lang/Object")), (&names[1], &class("java/lang/System")), (&names[2], &class("java/lang/Object")), ("notes.txt", b"kept"), ("folder/", b"")]);
        Self::part(None).with("classes.dex", dex).with("guest.jar", jar).with("res/icon.png", b"picture".to_vec())
    }
    pub fn native() -> Self { Self::part(Some("config.arm64_v8a")).with("lib/arm64-v8a/libmain.so", elf(183)).with("lib/arm64-v8a/libgame.so", elf(183)) }
    pub fn with(mut self, name: &str, data: Vec<u8>) -> Self { self.files.insert(name.into(), data); self }
    pub fn without(mut self, name: &str) -> Self { self.files.remove(name).unwrap(); self }
    /// Replace something in what aapt2 says about it.
    pub fn saying(mut self, from: &str, to: &str) -> Self {
        let dump = String::from_utf8(self.files.remove("dump").unwrap()).unwrap();
        assert!(dump.contains(from), "{dump}");
        self.with("dump", dump.replace(from, to).into_bytes())
    }
    pub fn bytes(&self) -> Vec<u8> { zip(&self.files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>()) }
}

/// Changes good files in ways that repeat with every run.
pub struct Random(pub u64);
impl Random {
    pub fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end
    }
    /// A few bytes changed, a piece missing or a piece twice.
    pub fn damage(&mut self, good: &[u8]) -> Vec<u8> {
        let mut bad = good.to_vec();
        match self.below(8) {
            0 => bad.truncate(self.below(good.len())),
            1 => { let at = self.below(good.len()); let end = (at + self.below(64)).min(good.len()); bad.drain(at..end); }
            2 => { let at = self.below(good.len()); let end = (at + self.below(64)).min(good.len()); bad.splice(at..at, good[at..end].iter().copied()); }
            // The most and the least that fit are where sums go wrong.
            3 => { let at = self.below(good.len() - 4); let value = [[0; 4], [255; 4], [255, 255, 255, 127]][self.below(3)]; bad[at..at + 4].copy_from_slice(&value); }
            _ => for _ in 0..=self.below(3) { let at = self.below(good.len()); bad[at] ^= 1 << self.below(8); }
        }
        bad
    }
}
