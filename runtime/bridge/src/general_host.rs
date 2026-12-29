//! Binds the app's native methods and passes their calls on.
use super::{abi, enter, owns_session, Env, Handle};
use abi::general::{self as g, Plan};
use std::{cell::RefCell, ffi::{CStr, CString}, fmt::Write, io};

mod arrays;
mod entries;
pub(crate) mod jni;
mod reflection;
mod strings;
pub(crate) mod wire;
use entries::Argument;
use jni::{Class, Jni, Object};

/// What a native method gave, while its objects are known to live.
enum Returned<'j> { Number(i64), Object(Option<Object<'j>>) }
/// The same for Java.
enum Outcome { Number(i64), Object(Handle) }
impl Outcome { fn number(self) -> Option<i64> { match self { Self::Number(number) => Some(number), Self::Object(_) => None } } }

struct Owner { class: Class, bound: bool }
/// The plan takes some 20 KB, and Java's threads here have a small stack.
struct Session { plan: Box<Plan>, owners: Vec<Owner> }
// Java objects may only be let go inside a native method, so nothing happens when the thread ends.
thread_local! { static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) }; }

fn refuse<T>(why: &str) -> Option<T> { eprintln!("DDB {why}"); None }

/// The number of the window's picture, its width and its height.
fn geometry(jni: Jni, surface: &Object) -> Option<[i64; 3]> {
    let all = jni.number(surface, c"android/view/Surface", c"ddbGeometrySnapshot")?;
    let geometry = [all >> 32, (all >> 16) & 0xffff, all & 0xffff];
    (geometry[0] >= 1 && geometry[1..].iter().all(|side| (1..=2048).contains(side))).then_some(geometry)
}
/// If this is the app's own context or assets, and not just any object of that class.
fn is_current(jni: Jni, signature: usize, object: &Object) -> bool {
    let (method, class) = if signature == 35 { (c"ddbIsCurrentContext", c"android/content/Context") } else { (c"ddbIsCurrentAssetManager", c"android/content/res/AssetManager") };
    jni.agrees(c"ddb/runtime/ManagedProcess", method, class, object) == Some(true)
}

impl Session {
    fn release(self, jni: Jni) -> Option<()> {
        // All of them, also when one fails.
        self.owners.into_iter().map(|owner| {
            let unbound = if owner.bound { jni.unregister(&owner.class) } else { Some(()) };
            jni.forget(owner.class).and(unbound)
        }).fold(Some(()), Option::and)
    }

    fn bind(&mut self, jni: Jni) -> Option<()> {
        for (number, owner) in self.owners.iter_mut().enumerate() {
            let mut methods = Vec::new();
            for (id, method) in self.plan.methods[..self.plan.method_count].iter().enumerate().filter(|(_, method)| method.owner == number) {
                let mut buffer = [0; g::MAX_DESCRIPTOR];
                let signature = CStr::from_bytes_with_nul(method.descriptor(&self.plan, &mut buffer)?).ok()?;
                methods.push((CStr::from_bytes_until_nul(&method.name).ok()?, CString::from(signature), entries::entry(method.signature, id)?));
            }
            if methods.is_empty() { continue; }
            // SAFETY: The function was chosen by the signature.
            unsafe { jni.register(&owner.class, &methods) }?;
            owner.bound = true;
        }
        Some(())
    }

    /// Checks an object for a method, and adds what the ARM64 side gets to know of it.
    fn describe(&self, jni: Jni, method: &g::Method, receiver: &Object, object: Option<&Object>, packet: &mut g::Call, message: &mut String) -> Option<()> {
        let signature = method.signature;
        match (signature, object) {
            (22 | 36..=38, object) => {
                let Some(now) = object.and_then(|object| geometry(jni, object)) else { return refuse("unsupported JNI Surface argument: invalid managed Surface identity or geometry"); };
                if g::surface_int_signature(signature) { packet.surface_int = Some(i32::try_from(packet.args[0]).ok()?); }
                (packet.kind, packet.args) = (g::REF_SURFACE, now);
            }
            (29 | 35 | g::ASSETS_VOID, object) => {
                if !object.is_some_and(|object| is_current(jni, signature, object)) {
                    return refuse(if signature == 35 { "unsupported JNI Context argument: not the app's current activity" } else { "unsupported JNI AssetManager argument: not the current admitted package asset manager" });
                }
                packet.kind = g::REF_ASSET;
            }
            (_, None) => packet.kind = g::REF_NULL,
            (16 | 17 | 31..=34 | 39, Some(object)) => {
                let Some(text) = jni.text(object) else { return refuse("unsupported JNI String argument: exceeds bounds or actual JNI conversion failed"); };
                (packet.kind, packet.utf16, packet.utf8) = (g::REF_STRING, text.0.len(), text.1.len());
                strings::add(message, &text);
            }
            (21 | g::APP_REF_VOID | g::APP_REF_BOOL, Some(object)) => {
                // Any class with native methods, or the one that the signature has.
                let fits = |&owner: &usize| (if method.reference_class == g::NO_OWNER { self.owners[owner].bound } else { owner == method.reference_class })
                    && jni.is_of(object, &self.owners[owner].class) == Some(true);
                let Some(owner) = (0..self.owners.len()).find(fits) else { return refuse("unsupported JNI object argument: class is outside admitted declarations"); };
                (packet.kind, packet.owner) = (g::REF_OBJECT, owner);
                packet.alias = !method.is_static && jni.same(receiver, object)?;
            }
            (_, Some(object)) => {
                let kind = g::array_signature(signature)?.0;
                let Some(numbers) = jni.numbers(object, kind) else { return refuse("unsupported JNI array argument: type, length, or region exceeds admitted bounds"); };
                (packet.kind, packet.args[0]) = (kind, i64::try_from(numbers.len()).ok()?);
                arrays::add(message, kind, &numbers);
            }
        }
        Some(())
    }

    fn call<'j>(&self, jni: Jni<'j>, receiver: Object<'j>, id: usize, numbers: &[i64], mut objects: Vec<Option<Object<'j>>>) -> Option<Returned<'j>> {
        let method = self.plan.methods[..self.plan.method_count].get(id)?;
        let class = &self.owners.get(method.owner)?.class;
        // Of a subclass the ARM64 side would not know.
        if !(if method.is_static { jni.same(&receiver, class)? } else { jni.is_of(&receiver, class)? }) { return None; }
        let mut packet = g::Call::primitives([0; 3]);
        for (to, from) in packet.args.iter_mut().zip(numbers) { *to = *from; }
        packet.fourth = numbers.get(3).copied();
        let mut message = String::new();
        if method.signature == g::REFLECTION {
            packet.kind = g::REF_REFLECTION;
            let [class, member, array] = objects.as_slice() else { return None; };
            packet.args[1] = i64::from(class.is_some()) | i64::from(member.is_some()) << 1;
            packet.args[2] = match array { None => -1, Some(array) => jni.count(array)?.into() };
            if packet.args[2] > g::REFLECTION_ARGS as i64 { return refuse("JNI reflection refused: Object[] exceeds argument bound"); }
        } else if let Some(first) = objects.first() {
            self.describe(jni, method, &receiver, first.as_ref(), &mut packet, &mut message)?;
        }
        if method.signature == 34 {
            let [first, second] = objects.as_slice() else { return None; };
            let mut header = g::SecondString::absent();
            let mut contents = String::new();
            if let Some(second) = second {
                let Some(text) = jni.text(second) else { return refuse("unsupported JNI second String argument: exceeds bounds or actual JNI conversion failed"); };
                let alias = match first { Some(first) => jni.same(first, second)?, None => false };
                header = g::SecondString { kind: g::REF_STRING, alias, utf16: text.0.len(), utf8: text.1.len() };
                strings::add(&mut contents, &text);
            }
            if !header.valid(packet) { return None; }
            writeln!(message, "SECOND_STRING {} {} {} {}\n{contents}", header.kind, u8::from(header.alias), header.utf16, header.utf8).ok()?;
            message.pop();
        }
        if !method.valid_packet(packet, self.owners.len()) { return None; }

        let (mut reader, mut writer) = (io::stdin().lock(), io::stdout().lock());
        wire::say(&mut writer, &format!("JVM_GENERAL_CALL {id} {packet}\n{message}"))?;

        if method.signature == g::REFLECTION {
            let [class, member, array] = <[_; 3]>::try_from(objects).ok()?;
            return reflection::serve(jni, [Some(receiver), class, member, array], &mut reader, &mut writer);
        }
        let argument = if objects.is_empty() { None } else { objects.swap_remove(0) };
        if matches!(method.signature, 30 | 31) { return strings::finish(jni, method.signature, packet, argument, &mut reader); }
        if g::array_signature(method.signature).is_some() { return arrays::finish(jni, method.signature, packet, argument, &mut reader); }
        let result = wire::line(&mut reader)?.strip_prefix("GENERAL_RETURN ")?.parse().ok()?;
        // Another thread may have changed or closed these in the meantime.
        if packet.kind == g::REF_SURFACE && geometry(jni, argument.as_ref()?) != Some(packet.args) { return refuse("managed Surface changed or retired during native presentation"); }
        if packet.kind == g::REF_ASSET && !is_current(jni, method.signature, argument.as_ref()?) { return refuse("admitted AssetManager retired during native call"); }
        g::result_valid(method.signature, result).then_some(Returned::Number(result))
    }
}

/// A native method was called.
///
/// # Safety
/// The environment and the objects must be those that Java gave to the native method.
unsafe fn call(env: *mut Env, receiver: Handle, id: usize, arguments: &[Argument]) -> Option<Outcome> {
    enter(env, |jni| {
        if !owns_session() { return None; }
        let (mut numbers, mut objects) = (Vec::new(), Vec::new());
        for argument in arguments {
            match *argument { Argument::Number(number) => numbers.push(number), Argument::Object(object) => objects.push(jni.object(object)) }
        }
        let receiver = jni.object(receiver)?;
        SESSION.with_borrow(|session| Some(match session.as_ref()?.call(jni, receiver, id, &numbers, objects)? {
            Returned::Number(number) => Outcome::Number(number),
            Returned::Object(object) => Outcome::Object(object.map_or(std::ptr::null_mut(), |object| object.handle())),
        }))
    })
}

/// Lets the classes go. Fails if none were bound.
pub(crate) fn release(jni: Jni) -> Option<()> { SESSION.take()?.release(jni) }

/// Binds the classes' native methods, once the ARM64 side has them all.
pub(crate) fn bind(jni: Jni, classes: &Object, declarations: &Object) -> Option<()> {
    let declarations = String::from_utf8(jni.utf8(declarations, g::MAX_PLAN_BYTES)?).ok()?;
    let mut lines = declarations.strip_suffix('\n')?.split('\n');
    let plan = Box::new(Plan::read(|buffer| {
        let line = lines.next()?;
        buffer.get_mut(..line.len())?.copy_from_slice(line.as_bytes());
        Some(line.len())
    })?);
    if lines.next().is_some() || usize::try_from(jni.count(classes)?) != Ok(plan.class_count) { return None; }
    let mut session = Session { plan, owners: Vec::new() };
    let bound = (|| {
        for number in 0..session.plan.class_count {
            let class = jni.element(classes, i32::try_from(number).ok()?)??;
            session.owners.push(Owner { class: jni.keep(&class)?, bound: false });
        }
        let (mut reader, mut writer) = (io::stdin().lock(), io::stdout().lock());
        wire::say(&mut writer, &format!("JVM_GENERAL\n{declarations}"))?;
        wire::hears(&mut reader, "REGISTER_GENERAL")?;
        session.bind(jni)?;
        wire::say(&mut writer, "GENERAL_BOUND\n")?;
        wire::hears(&mut reader, "GENERAL_ACK")
    })();
    if bound.is_none() { session.release(jni); return None; }
    SESSION.set(Some(session));
    Some(())
}
