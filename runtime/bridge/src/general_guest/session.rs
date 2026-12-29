//! The calls that the Java side asks for, one after another.
use super::{arrays, eos, input, live, owner_state, packs, patch, play, references::Ref, reflection, refresh, strings::{self, Holder, Text}, threads, wire, g, Env, Handle, State};
use core::{ffi::CStr, mem::{transmute, transmute_copy}, ptr::null_mut};
use ddb_system::{Library, GRAPHICS};

const NO_WINDOWS: i32 = 26;
const NO_ASSETS: i32 = 27;
const NO_AUDIO: i32 = 28;

/// What the launcher's own libraries offer. Surfaces and assets that a call gets
/// are usable from `begin` to `end`.
pub(super) struct Services {
    surface_begin: unsafe extern "C" fn(Handle, Handle, u32, i32, i32) -> i32,
    surface_end: unsafe extern "C" fn(Handle, Handle) -> i32,
    surface_finish: Finish,
    asset_begin: unsafe extern "C" fn(Handle, Handle) -> i32,
    asset_end: unsafe extern "C" fn(Handle, Handle) -> i32,
    asset_finish: Finish,
    audio_finish: Finish,
}
type Finish = unsafe extern "C" fn() -> i32;
/// `T` must be the type of that function.
unsafe fn function<T>(library: Library, name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<Handle>()); }
    library.symbol(name).map(|f| transmute_copy(&f))
}
impl Services {
    /// Or the code with which to end.
    pub unsafe fn open() -> Result<Self, i32> {
        let started = |library, name| function::<Finish>(library, name).filter(|start| start() == 0).map(|_| ());
        let android = Library::open(c"/fixture/libandroid.so").ok_or(NO_WINDOWS)?;
        let audio = || Library::open(c"/fixture/libOpenSLES.so");
        let surface = || Some((function(android, c"ddb_surface_persistent_begin")?, function(android, c"ddb_surface_persistent_end")?, function(android, c"ddb_surface_persistent_finish")?));
        let (surface_begin, surface_end, surface_finish) = surface().ok_or(NO_WINDOWS)?;
        let assets = || {
            started(android, c"ddb_installed_asset_session_start")?;
            Some((function(android, c"ddb_installed_asset_scope_begin")?, function(android, c"ddb_installed_asset_scope_end")?, function(android, c"ddb_installed_asset_session_end")?))
        };
        let (asset_begin, asset_end, asset_finish) = assets().ok_or(NO_ASSETS)?;
        let sound = || { let audio = audio()?; started(audio, c"ddb_installed_audio_start")?; function(audio, c"ddb_installed_audio_finish") };
        let audio_finish = sound().ok_or(NO_AUDIO)?;
        Ok(Self { surface_begin, surface_end, surface_finish, asset_begin, asset_end, asset_finish, audio_finish })
    }
}

/// Returns `None` if either side did something wrong.
pub(super) unsafe fn run(env: *mut Env, services: &Services) -> Option<()> {
    let (mut count, mut used_assets) = (0, false);
    loop {
        let mut line = [0; 192];
        let line = wire::line(&mut line)?;
        if line == b"END" { break; }
        if count >= g::MAX_CALLS && !live() { return None; }
        let target = owner_state(env)?.prepare(count, line)?;
        used_assets |= owner_state(env)?.packet.kind == g::REF_ASSET;
        if target.renders { before_frame(env, count); }
        let result = target.scoped(env, services)?;
        if threads::failed() { return None; }
        owner_state(env)?.finish(result)?;
        count += 1;
    }
    // A real app may read all its assets by itself.
    let good = (services.surface_finish)() == 0 && !threads::failed() && (used_assets || live())
        && (services.asset_finish)() == 0 && wire::say(format_args!("ASSET_END_ACK"))
        && (services.audio_finish)() == 0 && wire::say(format_args!("AUDIO_END_ACK"))
        && count > 0 && wire::say(format_args!("GENERAL_END"));
    good.then_some(())
}
/// What waits for the app's main thread, on which each frame begins.
unsafe fn before_frame(env: *mut Env, count: usize) {
    packs::deliver(env);
    play::deliver(env);
    eos::explain(count);
    if live() { patch::frame(); }
    input::deliver(env);
}

enum Returned { Number(i64), Object(Handle) }
/// One function of the app, with its arguments.
struct Target { function: Handle, signature: usize, packet: g::Call, receiver: Handle, argument: Handle, second: Handle, renders: bool }

impl State {
    /// Read a call and what belongs to it.
    fn prepare(&mut self, count: usize, line: &[u8]) -> Option<Target> {
        let mut fields = line.split(|b| *b == b' ');
        if fields.next()? != b"C" { return None; }
        let id = g::index(fields.next()?)?;
        let packet = g::Call::parse(fields)?;
        if id >= self.plan.method_count || self.native[id].is_null() || self.failed { return None; }
        let method = self.plan.methods[id];
        if !method.valid_packet(packet, self.plan.class_count) { return None; }
        self.packet = packet;
        if packet.kind == g::REF_STRING { self.texts[Holder::First as usize].receive(packet.utf16, packet.utf8)?; }
        if method.signature == 34 { self.receive_second()?; }
        if matches!(packet.kind, g::REF_BYTE_ARRAY | g::REF_INT_ARRAY) { arrays::receive(self)?; }
        self.active_method = Some(id);
        self.references.begin(count);
        Some(Target {
            function: self.native[id], signature: method.signature, packet,
            receiver: self.references.open(Ref::Receiver),
            argument: self.references.open_if(Ref::Argument, !matches!(packet.kind, g::REF_NONE | g::REF_NULL | g::REF_REFLECTION)),
            second: self.references.open_if(Ref::Second, self.second.kind == g::REF_STRING),
            renders: refresh::running() && method.signature == 3 && method.bytes() == b"nativeRender",
        })
    }
    fn receive_second(&mut self) -> Option<()> {
        let mut line = [0; 80];
        let fields = wire::line(&mut line)?.strip_prefix(b"SECOND_STRING ")?;
        self.second = g::SecondString::parse(fields.split(|b| *b == b' '))?;
        if !self.second.valid(self.packet) { return None; }
        if self.second.kind != g::REF_STRING { return Some(()); }
        self.texts[Holder::Second as usize].receive(self.second.utf16, self.second.utf8)?;
        (!self.second.alias || self.texts[Holder::First as usize].same(&self.texts[Holder::Second as usize])).then_some(())
    }
    /// Tell the result, and end all that belongs to the call.
    fn finish(&mut self, result: Returned) -> Option<()> {
        if self.failed || self.texts.iter().any(Text::borrowed) { return None; }
        let signature = self.plan.methods[self.active_method?].signature;
        match result {
            Returned::Number(n) => if !g::result_valid(signature, n) || !wire::say(format_args!("GENERAL_RESULT {n}")) { return None; },
            Returned::Object(object) if signature == g::REFLECTION => reflection::receipt(self, object)?,
            Returned::Object(object) if g::array_signature(signature).is_some() => arrays::receipt(self, object, signature)?,
            Returned::Object(object) => strings::receipt(self, object, signature)?,
        }
        self.active_method = None;
        self.references.end();
        self.texts.iter_mut().for_each(Text::clear);
        self.second = g::SecondString::absent();
        self.made = None;
        self.arrays.clear();
        self.reflection.clear();
        arrays::expire_locals(-1, null_mut());
        Some(())
    }
}

/// Call a native method with the types that its signature has.
macro_rules! native { ($target:expr, $env:expr; $($value:expr => $type:ty),*; $result:ty) => {
    transmute::<Handle, unsafe extern "system" fn(*mut Env, Handle $(, $type)*) -> $result>($target.function)($env, $target.receiver $(, $value)*)
} }
/// The same, where the signature also says which of the four simple results it has.
macro_rules! simple { ($target:expr, $env:expr; $($value:expr => $type:ty)?) => {
    match $target.signature % 4 {
        0 => { native!($target, $env; $($value => $type)?; ()); 0 }
        1 => i64::from(native!($target, $env; $($value => $type)?; i32)),
        2 => native!($target, $env; $($value => $type)?; i64),
        _ => i64::from(native!($target, $env; $($value => $type)?; u8)),
    }
} }
impl Target {
    /// Call it. A surface or assets only last for the call.
    unsafe fn scoped(&self, env: *mut Env, services: &Services) -> Option<Returned> {
        match self.packet.kind {
            g::REF_SURFACE => {
                let [generation, width, height] = self.packet.args;
                if (services.surface_begin)(env.cast(), self.argument, generation as u32, width as i32, height as i32) != 0 { return None; }
                let result = self.call(env);
                let kept = (services.surface_end)(env.cast(), self.argument);
                if !matches!(kept, 0 | 1) { return None; }
                // The graphics have a channel of their own.
                let words = [15, kept as u32, generation as u32, width as u32, height as u32, 0].map(u32::to_le_bytes);
                if !GRAPHICS.write_all(words.as_flattened()) { return None; }
                result
            }
            g::REF_ASSET => {
                if (services.asset_begin)(env.cast(), self.argument) != 0 { return None; }
                let result = self.call(env);
                if (services.asset_end)(env.cast(), self.argument) != 0 { return None; }
                result
            }
            _ => self.call(env),
        }
    }
    /// The numbers are places in `g::SIGNATURES`.
    unsafe fn call(&self, env: *mut Env) -> Option<Returned> {
        let ([a, b, c], object) = (self.packet.args, self.argument);
        Some(Returned::Number(match self.signature {
            0..=3 => simple!(self, env;),
            4..=7 => simple!(self, env; a as i32 => i32),
            8..=11 => simple!(self, env; a => i64),
            12..=15 => simple!(self, env; a as u8 => u8),
            16 | 21 | 35 | 36 | g::APP_REF_VOID => { native!(self, env; object => Handle; ()); 0 }
            17 => { native!(self, env; a as i32 => i32, object => Handle, b => i64; ()); 0 }
            18 => { native!(self, env; a as i32 => i32, b as i32 => i32; ()); 0 }
            19 => { native!(self, env; a => i64, b => i64; ()); 0 }
            20 => { native!(self, env; a => i64, b => i64, c as u8 => u8; ()); 0 }
            22 | 29 => i64::from(native!(self, env; object => Handle; i32)),
            23 | 24 => { native!(self, env; object => Handle; ()); return Some(Returned::Object(null_mut())); }
            25 | 26 | 30 => return Some(Returned::Object(native!(self, env;; Handle))),
            27 | 28 | 31 => return Some(Returned::Object(native!(self, env; object => Handle; Handle))),
            32 => { native!(self, env; a => i64, b => i64, c => i64, object => Handle; ()); 0 }
            33 => { native!(self, env; a => i64, b => i64, object => Handle; ()); 0 }
            34 => { native!(self, env; a as i32 => i32, object => Handle, self.second => Handle, b => i64; ()); 0 }
            37 => { native!(self, env; self.packet.surface_int? => i32, object => Handle; ()); 0 }
            38 => i64::from(native!(self, env; self.packet.surface_int? => i32, object => Handle; u8)),
            39 | g::APP_REF_BOOL => i64::from(native!(self, env; object => Handle; u8)),
            40 => { native!(self, env; a as i32 => i32, b as i32 => i32, c as i32 => i32, self.packet.fourth? as i32 => i32; ()); 0 }
            41 => { native!(self, env; a => i64, b => i64, c => i64, self.packet.fourth? => i64; ()); 0 }
            g::REFLECTION => {
                let [class, method, array] = reflection::prepare(owner_state(env)?);
                return Some(Returned::Object(native!(self, env; a => i64, class => Handle, method => Handle, array => Handle; Handle)));
            }
            _ => return None,
        }))
    }
}
