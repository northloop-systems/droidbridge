//! Does what the app wants from Java, in the thread that is the partner of the app's.
use super::{buffers, give_up, jni::{Env, Object}, natives, shared, text};
use crate::link::{ask, jni::*, Channel, Message, Side, PAYLOAD};
use std::{ffi::CString, ptr};

pub struct Work {
    env: Env,
    /// The first parts of something large that the app sends.
    parts: Vec<u8>,
    /// Text that the app reads piece by piece.
    text: Vec<u8>,
}

fn name(bytes: &[u8]) -> CString { CString::new(bytes).unwrap_or_default() }
/// Two texts with a zero between them.
fn names(bytes: &[u8]) -> (&[u8], &[u8]) {
    let middle = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    (&bytes[..middle], bytes.get(middle + 1..).unwrap_or(&[]))
}

impl Work {
    pub fn new(env: Env) -> Self { Self { env, parts: Vec::new(), text: Vec::new() } }

    /// The app follows the rules of JNI. Where it does not, Java may break as it would on Android;
    /// both run in the same sandbox.
    pub fn serve(&mut self, channel: &Channel, message: Message) {
        let env = self.env;
        let [first, second, third, fourth, fifth, _] = message.numbers;
        let function = first as usize;
        let answer = |number: u64| channel.answer(Side::Host, [number, 0], &[]);
        match message.what {
            // SAFETY: The app's side only has numbers of functions like this here.
            ask::PLAIN => answer(unsafe { env.plain(function, [second, third, fourth, fifth]) }),
            ask::METHOD => {
                // Java copies them before the method runs, which may use the channel again.
                let values = channel.payload().as_ptr().expose_provenance() as u64;
                let (object, method, class) = (if function >= CALL_STATIC { shared().owner(second, third) } else { second }, third, fourth);
                let exact = (CALL_NONVIRTUAL..CALL_NONVIRTUAL + 30).contains(&function);
                let base = if exact { CALL_NONVIRTUAL } else if function < CALL { function } else if function < CALL_STATIC { CALL } else { CALL_STATIC };
                let kind = TYPES[(function - base) / 3];
                // SAFETY: The app's side made sure that the values fit the method.
                answer(unsafe { env.plain_of(kind, function, if exact { [object, class, method, values] } else { [object, method, values, 0] }) });
            }
            // SAFETY: These take an object or class, and a field.
            ask::GET_FIELD => answer(unsafe { env.plain_of(TYPES[function - if function >= GET_STATIC { GET_STATIC } else { GET }], function, [second, third, 0, 0]) }),
            ask::SET_FIELD => {
                let kind = TYPES[function - if function >= SET_STATIC { SET_STATIC } else { SET }];
                // SAFETY: As above, with a value.
                unsafe { env.set(kind, function, second, third, fourth); }
                answer(0);
            }
            ask::FIND_CLASS => {
                let name = text::new(env, channel.payload());
                let found = env.call_with(shared().class, shared().find, name);
                env.delete(name);
                answer(found.0);
            }
            ask::MEMBER => {
                let (wanted, signature) = names(channel.payload());
                let (wanted, signature) = (name(wanted), name(signature));
                // SAFETY: They take a class and two texts.
                let found = unsafe { env.plain(function, [second, wanted.as_ptr().expose_provenance() as u64, signature.as_ptr().expose_provenance() as u64, 0]) };
                answer(shared().method(found));
            }
            ask::REFLECTED => {
                // SAFETY: It takes a method or constructor.
                let method = unsafe { env.plain(FROM_REFLECTED_METHOD, [first, 0, 0, 0]) };
                let signature = env.call_with(shared().class, shared().signature, Object(first));
                let bytes = text::of(env, signature);
                env.delete(signature);
                channel.answer(Side::Host, [shared().method(method), 0], &[&bytes]);
            }
            ask::THROW => {
                let message = name(channel.payload());
                let message = if second == 0 { 0 } else { message.as_ptr().expose_provenance() as u64 };
                // SAFETY: It takes a class, and text or null.
                answer(unsafe { env.plain(THROW_NEW, [first, message, 0, 0]) });
            }
            ask::REGISTER => {
                let (wanted, signature) = names(channel.payload());
                let (wanted, signature) = (wanted.to_vec(), signature.to_vec());
                answer(if natives::bind(env, Object(first), &wanted, &signature, second) { 0 } else { u64::MAX });
            }

            ask::MORE => { self.parts.extend_from_slice(channel.payload()); answer(0); }
            ask::NEW_STRING => {
                let units: Vec<u16> = self.whole(channel).chunks_exact(2).map(|unit| u16::from_ne_bytes([unit[0], unit[1]])).collect();
                answer(text::new_of(env, &units).0);
            }
            ask::NEW_STRING_UTF => { let all = self.whole(channel); answer(text::new(env, &all).0); }
            ask::STRING_PART => {
                let (start, count, done) = (third as i32, fourth as i32, fifth as i64);
                if done == 0 && !is_within(start.into(), count.into(), text::length(env, Object(first))) {
                    // SAFETY: There is no such part, so it only throws an exception.
                    unsafe { env.plain(STRING_REGION, [first, start as u64, count as u64, 0]); }
                    return answer(1);
                }
                let size = (i64::from(count) - done).clamp(0, PAYLOAD as i64 / 2);
                // SAFETY: The space is large enough, starts at a multiple of eight, and any bytes are numbers.
                let (_, space, _) = unsafe { channel.space().align_to_mut::<u16>() };
                if size > 0 { text::read(env, Object(first), i64::from(start) + done, &mut space[..size as usize]); }
                channel.answer_in_place(Side::Host, [0, 0], size as usize * 2);
            }
            ask::STRING_PART_UTF => self.text_part(channel, Object(first), second as i32, third as i64, fourth),
            ask::ARRAY_KIND => {
                const IS_INSTANCE: usize = 32;
                // SAFETY: It takes an object and a class.
                let kind = shared().arrays.iter().position(|class| unsafe { env.plain(IS_INSTANCE, [first, class.0, 0, 0]) } & 0xff != 0);
                answer(kind.unwrap_or_else(|| give_up("the app takes something for an array of numbers")) as u64 + 1);
            }
            ask::ARRAY_GET | ask::ARRAY_SET => array_part(env, channel, message),

            ask::BUFFER_NEW => answer(buffers::of_app(env, first, second).0),
            ask::BUFFER_ADDRESS => channel.answer(Side::Host, buffers::find(env, Object(first)), &[]),
            _ => give_up("the app's side asks for something unknown"),
        }
    }

    fn whole(&mut self, channel: &Channel) -> Vec<u8> {
        let mut all = std::mem::take(&mut self.parts);
        all.extend_from_slice(channel.payload());
        all
    }
    /// The answer has the size of all, and the next piece. After the end there is only the size.
    fn text_part(&mut self, channel: &Channel, string: Object, start: i32, count: i64, done: u64) {
        if done == 0 || done == u64::MAX {
            let length = text::length(self.env, string);
            let count = if count == i64::MAX { length - i64::from(start) } else { count };
            if !is_within(start.into(), count, length) {
                // SAFETY: There is no such part, so it only throws an exception.
                unsafe { self.env.plain(STRING_UTF_REGION, [string.0, start as u64, count as u64, 0]); }
                return channel.answer(Side::Host, [0, 0], &[]);
            }
            let mut units = vec![0; count as usize];
            text::read(self.env, string, start.into(), &mut units);
            self.text = text::encode(&units);
        }
        let total = self.text.len();
        let rest = &self.text[total.min(usize::try_from(done).unwrap_or(usize::MAX))..];
        let last = rest.len() <= PAYLOAD;
        channel.answer(Side::Host, [total as u64, 0], &[&rest[..rest.len().min(PAYLOAD)]]);
        if last { self.text = Vec::new(); }
    }
}

fn is_within(start: i64, count: i64, length: i64) -> bool { start >= 0 && count >= 0 && start + count <= length }

fn array_part(env: Env, channel: &Channel, message: Message) {
    let [array, kind, start, count, done, _] = message.numbers;
    let get = message.what == ask::ARRAY_GET;
    let (kind, start, count) = (kind as usize - 1, start as i32, count as i32);
    let function = if get { GET_REGION } else { SET_REGION } + kind;
    // SAFETY: It takes an array.
    let length = unsafe { env.plain(ARRAY_LENGTH, [array, 0, 0, 0]) } as i32;
    if done == 0 && !is_within(start.into(), count.into(), length.into()) {
        // SAFETY: There is no such part, so it only throws an exception.
        unsafe { env.plain(function, [array, start as u64, count as u64, 0]); }
        return channel.answer(Side::Host, [1, 0], &[]);
    }
    let size = SIZES[kind];
    let most = if get { PAYLOAD } else { channel.payload().len() } / size;
    let part = (i64::from(count) - done as i64).clamp(0, most as i64);
    // SAFETY: The part is in the array, as the app's side goes on where it was. The space is large
    // enough, and starts at a multiple of eight.
    unsafe { env.plain(function, [array, (i64::from(start) + done as i64) as u64, part as u64, ptr::from_mut(channel.space()).cast::<u8>().expose_provenance() as u64]); }
    channel.answer_in_place(Side::Host, [0, 0], if get { part as usize * size } else { 0 });
}
