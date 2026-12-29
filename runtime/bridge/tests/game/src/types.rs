//! Methods with all kinds of arguments and results. What is passed says what they do.
use crate::{jni::Jni, see};
use ddb_fixture_jni::{Env, Handle};
use std::ptr::null_mut;

const CLASS: &str = "org/example/Types";
macro_rules! simple { ($name:ident($($arg:ident: $type:ty),*) -> $result:ty $body:block) => { unsafe extern "system" fn $name(_: *mut Env, _: Handle $(, $arg: $type)*) -> $result $body } }
simple!(nothing() -> () { see("nothing") });
simple!(int() -> i32 { i32::MIN });
simple!(long() -> i64 { i64::MIN });
simple!(int_long(a: i32) -> i64 { i64::from(a) * 3 });
simple!(int_yes(a: i32) -> u8 { u8::from(a > 0) });
simple!(long_int(a: i64) -> i32 { (a >> 32) as i32 });
simple!(long_long(a: i64) -> i64 { !a });
simple!(yes_int(a: u8) -> i32 { i32::from(a) + 5 });
simple!(yes_yes(a: u8) -> u8 { a ^ 1 });
simple!(bad_yes() -> u8 { 2 });
simple!(ints(a: i32, b: i32) -> () { see(format!("ints {a} {b}")) });
simple!(longs(a: i64, b: i64) -> () { see(format!("longs {a} {b}")) });
simple!(longs_yes(a: i64, b: i64, c: u8) -> () { see(format!("longs {a} {b} {c}")) });
simple!(four_ints(a: i32, b: i32, c: i32, d: i32) -> () { see(format!("ints {a} {b} {c} {d}")) });
simple!(four_longs(a: i64, b: i64, c: i64, d: i64) -> () { see(format!("longs {a} {b} {c} {d}")) });

fn show(jni: Jni, text: Handle) -> String { if text.is_null() { "null".into() } else { format!("{:?}", String::from_utf16_lossy(&jni.units(text))) } }
unsafe extern "system" fn int_text_long(env: *mut Env, _: Handle, a: i32, text: Handle, b: i64) { see(format!("{a} {} {b}", show(Jni(env), text))); }
unsafe extern "system" fn longs_text(env: *mut Env, _: Handle, a: i64, b: i64, text: Handle) { see(format!("{a} {b} {}", show(Jni(env), text))); }
unsafe extern "system" fn three_longs_text(env: *mut Env, _: Handle, a: i64, b: i64, c: i64, text: Handle) { see(format!("{a} {b} {c} {}", show(Jni(env), text))); }
unsafe extern "system" fn is_text(env: *mut Env, _: Handle, text: Handle) -> u8 { u8::from(show(Jni(env), text) == "\"yes\"") }
unsafe extern "system" fn two_texts(env: *mut Env, _: Handle, a: i32, one: Handle, two: Handle, b: i64) {
    let jni = Jni(env);
    see(format!("{a} {} {} {b} same {}", show(jni, one), show(jni, two), jni.same(one, two)));
    if !one.is_null() && !two.is_null() { assert!(jni.same(jni.class_of(one), jni.class_of(two))); }
    for text in [one, two] { jni.forget(text); }
}
unsafe extern "system" fn object(env: *mut Env, this: Handle, other: Handle) {
    let jni = Jni(env);
    if other.is_null() { return see("no object"); }
    let (class, own) = (jni.class_of(other), jni.class_of(this));
    see(format!("same object {} same class {}", jni.same(this, other), jni.same(class, own)));
    jni.forget(class);
    assert!(!jni.same(other, null_mut()));
}

unsafe extern "system" fn new_text(env: *mut Env, _: Handle) -> Handle { Jni(env).string(&"new 😀\0é".encode_utf16().collect::<Vec<_>>()) }
unsafe extern "system" fn text_text(env: *mut Env, _: Handle, text: Handle) -> Handle {
    let jni = Jni(env);
    if text.is_null() { return text; }
    match String::from_utf16(&jni.units(text)).unwrap().as_str() {
        "null" => null_mut(),
        "wide" => jni.string(&[0xd800, 65]),
        "utf" => {
            let made = jni.string_utf(c"caf\xc3\xa9");
            assert_eq!(jni.bytes(made), b"caf\xc3\xa9");
            assert!(!jni.same(made, text) && jni.same(jni.class_of(made), jni.class_of(text)));
            made
        }
        "twice" => { jni.string_utf(c"one"); jni.string_utf(c"two") }
        "foreign" => 0x10 as Handle,
        // SAFETY: The text is never used, nor given back.
        "borrow" => { unsafe { (*(*env).slots).get_string_chars.unwrap()(env, text, null_mut()); } text }
        "gone" => { jni.forget(text); text }
        "malformed" => jni.string_utf(c"\xff"),
        "long" => jni.string(&[65; 3000]),
        _ => text,
    }
}

unsafe extern "system" fn bytes(env: *mut Env, _: Handle, array: Handle) {
    let jni = Jni(env);
    if array.is_null() { return; }
    let data = jni.data(array);
    jni.change(array, 1, &data.iter().rev().skip(1).copied().collect::<Vec<_>>());
}
unsafe extern "system" fn new_bytes(env: *mut Env, _: Handle) -> Handle { Jni(env).array(&[0, 127, 128, 255]) }
unsafe extern "system" fn bytes_bytes(env: *mut Env, _: Handle, array: Handle) -> Handle {
    let jni = Jni(env);
    if array.is_null() { return array; }
    match jni.data(array).first() {
        None => null_mut(),
        Some(1) => { let new = jni.array(b"new"); assert!(!jni.same(jni.class_of(new), jni.class_of(jni.class_of(new)))); new }
        Some(2) => 0x10 as Handle,
        Some(3) => { jni.array(b"one"); jni.array(b"two") }
        Some(4) => { jni.change(array, 1, &[0; 9]); array }
        // SAFETY: The bridge refuses this.
        Some(5) => unsafe { (*(*env).slots).new_int_array.unwrap()(env, 1) },
        Some(_) => array,
    }
}
unsafe extern "system" fn numbers(env: *mut Env, _: Handle, array: Handle) {
    let mut all = [0; 3];
    // SAFETY: There is room for the numbers.
    unsafe {
        let table = &*(*env).slots;
        table.get_int_array_region.unwrap()(env, array, 0, 3, all.as_mut_ptr());
        for n in &mut all { *n = n.wrapping_sub(1); }
        table.set_int_array_region.unwrap()(env, array, 0, 3, all.as_ptr());
    }
}
unsafe extern "system" fn new_numbers(env: *mut Env, _: Handle) -> Handle {
    // SAFETY: The array is as large as what goes into it.
    unsafe {
        let table = &*(*env).slots;
        let array = table.new_int_array.unwrap()(env, 2);
        table.set_int_array_region.unwrap()(env, array, 0, 2, [i32::MIN, 7].as_ptr());
        array
    }
}
unsafe extern "system" fn numbers_numbers(_: *mut Env, _: Handle, array: Handle) -> Handle { array }

/// JNIBridge.invoke, for real Java objects. The number says what to do.
unsafe extern "system" fn invoke(env: *mut Env, this: Handle, what: i64, class: Handle, method: Handle, args: Handle) -> Handle {
    let jni = Jni(env);
    match what {
        0 => null_mut(),
        1 => {
            assert_eq!(jni.length(args), 2);
            let (first, second) = (jni.element(args, 0), jni.element(args, 1));
            if !second.is_null() || !jni.same(jni.class_of(first), class) { return null_mut(); }
            jni.forget(method);
            first
        }
        2 => jni.element(args, 2),
        3 => 0x10 as Handle,
        _ => this,
    }
}

pub fn register(jni: Jni) {
    let methods = [
        (c"nothing", c"()V", nothing as Handle), (c"int", c"()I", int as Handle), (c"long", c"()J", long as Handle), (c"badYes", c"()Z", bad_yes as Handle),
        (c"intLong", c"(I)J", int_long as Handle), (c"intYes", c"(I)Z", int_yes as Handle), (c"longInt", c"(J)I", long_int as Handle), (c"longLong", c"(J)J", long_long as Handle),
        (c"yesInt", c"(Z)I", yes_int as Handle), (c"yesYes", c"(Z)Z", yes_yes as Handle),
        (c"ints", c"(II)V", ints as Handle), (c"longs", c"(JJ)V", longs as Handle), (c"longsYes", c"(JJZ)V", longs_yes as Handle),
        (c"fourInts", c"(IIII)V", four_ints as Handle), (c"fourLongs", c"(JJJJ)V", four_longs as Handle),
        (c"intTextLong", c"(ILjava/lang/String;J)V", int_text_long as Handle), (c"longsText", c"(JJLjava/lang/String;)V", longs_text as Handle),
        (c"threeLongsText", c"(JJJLjava/lang/String;)V", three_longs_text as Handle), (c"isText", c"(Ljava/lang/String;)Z", is_text as Handle),
        (c"twoTexts", c"(ILjava/lang/String;Ljava/lang/String;J)V", two_texts as Handle),
        (c"object", c"(Ljava/lang/Object;)V", object as Handle), (c"own", c"(Lorg/example/Types;)V", object as Handle),
        (c"newText", c"()Ljava/lang/String;", new_text as Handle), (c"textText", c"(Ljava/lang/String;)Ljava/lang/String;", text_text as Handle),
        (c"bytes", c"([B)V", bytes as Handle), (c"newBytes", c"()[B", new_bytes as Handle), (c"bytesBytes", c"([B)[B", bytes_bytes as Handle),
        (c"numbers", c"([I)V", numbers as Handle), (c"newNumbers", c"()[I", new_numbers as Handle), (c"numbersNumbers", c"([I)[I", numbers_numbers as Handle),
        (c"invoke", c"(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;", invoke as Handle),
    ];
    assert_eq!(jni.register(CLASS, &methods), 0);
}
