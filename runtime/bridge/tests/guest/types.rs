//! Every kind of argument and result that Java can ask for.
use crate::session::{Session, Setup};

const METHODS: [&str; 31] = [
    "nothing ()V", "int ()I", "long ()J", "badYes ()Z", "intLong (I)J", "intYes (I)Z", "longInt (J)I", "longLong (J)J", "yesInt (Z)I", "yesYes (Z)Z",
    "ints (II)V", "longs (JJ)V", "longsYes (JJZ)V", "fourInts (IIII)V", "fourLongs (JJJJ)V", "intTextLong (ILjava/lang/String;J)V", "longsText (JJLjava/lang/String;)V",
    "threeLongsText (JJJLjava/lang/String;)V", "isText (Ljava/lang/String;)Z", "twoTexts (ILjava/lang/String;Ljava/lang/String;J)V", "object (Ljava/lang/Object;)V", "own (Lorg/example/Types;)V",
    "newText ()Ljava/lang/String;", "textText (Ljava/lang/String;)Ljava/lang/String;", "bytes ([B)V", "newBytes ()[B", "bytesBytes ([B)[B", "numbers ([I)V", "newNumbers ()[I", "numbersNumbers ([I)[I",
    "invoke (JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
];
fn start() -> Session {
    let plan: String = METHODS.iter().map(|m| format!("0 I {m}\n")).collect();
    let mut game = Setup::new().file("fixture/types", "").raw(&format!("1 {}\norg/example/Types\n{plan}", METHODS.len()));
    game.expect("GENERAL_READY");
    game.write("START\n");
    game
}
fn id(name: &str) -> usize { METHODS.iter().position(|m| m.split(' ').next() == Some(name)).unwrap() }
/// A call without a reference.
fn plain(name: &str, args: [i64; 3], fourth: &str) -> String { let [a, b, c] = args; format!("C {} {a} {b} {c} 0 32 0 0 0{fourth}\n", id(name)) }
/// The same with a string, or null.
fn with_text(name: &str, args: [i64; 3], text: Option<&str>) -> String {
    let [a, b, c] = args;
    let Some(text) = text else { return format!("C {} {a} {b} {c} 1 32 0 0 0\n", id(name)); };
    Session::request(text).replacen("C 0 0 0 0", &format!("C {} {a} {b} {c}", id(name)), 1)
}
fn with_array(name: &str, data: &str, digits: usize, kind: usize) -> String { format!("C {} {} 0 0 {kind} 32 0 0 0\n{data}\n", id(name), data.len() / digits) }
fn with_bytes(name: &str, data: &str) -> String { with_array(name, data, 2, 5) }

#[test]
fn numbers_go_both_ways() {
    let mut game = start();
    for (name, value, result) in [("nothing", 0, 0), ("int", 0, i64::from(i32::MIN)), ("long", 0, i64::MIN), ("intLong", -5, -15), ("intYes", 1, 1), ("intYes", -1, 0),
        ("longInt", -1 << 40, -256), ("longLong", i64::MAX, i64::MIN), ("yesInt", 1, 6), ("yesYes", 1, 0), ("yesYes", 0, 1)] {
        game.call(&plain(name, [value, 0, 0], ""), result);
    }
    game.call(&plain("ints", [-1, 2, 0], ""), 0);
    game.call(&plain("longs", [i64::MIN, 2, 0], ""), 0);
    game.call(&plain("longsYes", [3, 4, 1], ""), 0);
    game.call(&plain("fourInts", [1, -2, 3], " -4"), 0);
    game.call(&plain("fourLongs", [1, -2, 3], &format!(" {}", i64::MAX)), 0);
    assert_eq!(game.seen(), ["nothing", "ints -1 2", "longs -9223372036854775808 2", "longs 3 4 1", "ints 1 -2 3 -4", "longs 1 -2 3 9223372036854775807"]);
    game.end();
}

#[test]
fn texts_come_with_numbers() {
    let mut game = start();
    game.call(&with_text("intTextLong", [-1, 5, 0], Some("é\0😀")), 0);
    game.call(&with_text("intTextLong", [1, 5, 0], None), 0);
    game.call(&with_text("longsText", [1, 2, 0], Some("")), 0);
    game.call(&with_text("threeLongsText", [1, 2, 3], Some("text")), 0);
    game.call(&with_text("isText", [0; 3], Some("yes")), 1);
    game.call(&with_text("isText", [0; 3], Some("no")), 0);
    assert_eq!(game.seen(), ["-1 \"é\\0😀\" 5", "1 null 5", "1 2 \"\"", "1 2 3 \"text\""]);
    let first = || with_text("twoTexts", [1, 2, 0], Some("ab"));
    game.call(&format!("{}SECOND_STRING 2 0 2 2\n00610063\n6163\n", first()), 0);
    game.call(&format!("{}SECOND_STRING 2 0 2 2\n00610062\n6162\n", first()), 0);
    game.call(&format!("{}SECOND_STRING 2 1 2 2\n00610062\n6162\n", first()), 0);
    game.call(&format!("{}SECOND_STRING 1 0 0 0\n", first()), 0);
    game.call(&format!("{}SECOND_STRING 1 0 0 0\n", with_text("twoTexts", [1, 2, 0], None)), 0);
    assert_eq!(game.seen(), ["1 \"ab\" \"ac\" 2 same false", "1 \"ab\" \"ab\" 2 same false", "1 \"ab\" \"ab\" 2 same true", "1 \"ab\" null 2 same false", "1 null null 2 same true"]);
    // It is said to be the same string, but is another.
    game.write(&format!("{}SECOND_STRING 2 1 2 2\n00610063\n6163\n", first()));
    game.fails(25, "");
}

#[test]
fn objects_keep_their_identity() {
    let mut game = start();
    for name in ["object", "own"] {
        game.call(&format!("C {} 0 0 0 3 0 1 0 0\n", id(name)), 0);
        game.call(&format!("C {} 0 0 0 3 0 0 0 0\n", id(name)), 0);
        game.call(&format!("C {} 0 0 0 1 32 0 0 0\n", id(name)), 0);
        assert_eq!(game.seen(), ["same object true same class true", "same object false same class true", "no object"]);
    }
    game.end();
}

#[test]
fn texts_are_returned() {
    let mut game = start();
    game.write(&plain("newText", [0; 3], ""));
    game.expect("GENERAL_STRING_RESULT 3 8 14");
    game.expect("006e006500770020d83dde00000000e9");
    game.expect("6e657720eda0bdedb880c080c3a9");
    for (text, lines) in [("null", &["1 0 0"][..]), ("same", &["2 4 4"]), ("wide", &["3 2 4", "d8000041", "eda08041"]), ("utf", &["4 4 5", "00630061006600e9", "636166c3a9"])] {
        game.write(&with_text("textText", [0; 3], Some(text)));
        for (i, line) in lines.iter().enumerate() { game.expect(&if i == 0 { format!("GENERAL_STRING_RESULT {line}") } else { line.to_string() }); }
    }
    game.write(&with_text("textText", [0; 3], None));
    game.expect("GENERAL_STRING_RESULT 1 0 0");
    game.end();
}
#[test]
fn a_wrong_text_ends_the_game() {
    for (text, complaint) in [("twice", "does not have"), ("foreign", "does not have"), ("borrow", ""), ("gone", "does not have"), ("malformed", "NewStringUTF"), ("long", "NewString")] {
        let mut game = start();
        game.write(&with_text("textText", [0; 3], Some(text)));
        game.fails(25, complaint);
    }
}

#[test]
fn arrays_go_both_ways() {
    let mut game = start();
    let mut ask = |request: String, lines: &[&str]| {
        game.write(&request);
        game.expect(&format!("GENERAL_ARRAY_RESULT {}", lines[0]));
        for line in &lines[1..] { game.expect(line); }
    };
    ask(with_bytes("bytes", "01807f"), &["0 0 3", "018001"]);
    ask(format!("C {} 0 0 0 1 32 0 0 0\n", id("bytes")), &["0 0 0"]);
    ask(plain("newBytes", [0; 3], ""), &["3 4 0", "007f80ff"]);
    ask(with_bytes("bytesBytes", ""), &["1 0 0", ""]);
    ask(with_bytes("bytesBytes", "0102"), &["3 3 2", "0102", "6e6577"]);
    ask(with_bytes("bytesBytes", "ff"), &["2 1 1", "ff"]);
    ask(with_array("numbers", "000000010000000080000000", 8, 6), &["0 0 3", "00000000ffffffff7fffffff"]);
    ask(plain("newNumbers", [0; 3], ""), &["4 2 0", "8000000000000007"]);
    ask(with_array("numbersNumbers", "fffffffe", 8, 6), &["2 1 1", "fffffffe"]);
    game.end();
}
#[test]
fn a_wrong_array_ends_the_game() {
    for request in [with_bytes("bytesBytes", "02"), with_bytes("bytesBytes", "03"), with_bytes("bytesBytes", "04"), with_bytes("bytesBytes", "05"),
        with_array("numbers", "00000001", 8, 6), format!("C {} 2 0 0 5 32 0 0 0\n01\n", id("bytes")), format!("C {} 1 0 0 5 32 0 0 0\nzz\n", id("bytes"))] {
        let mut game = start();
        game.write(&request);
        game.fails(25, "");
    }
}
#[test]
fn a_wrong_number_ends_the_game() {
    let mut game = start();
    game.write(&plain("badYes", [0; 3], ""));
    game.fails(25, "");
}

#[test]
fn reflected_calls_ask_the_java_side() {
    let call = |what: i64, there: i64, length: i64| format!("C {} {what} {there} {length} 8 32 0 0 0\n", id("invoke"));
    let mut game = start();
    game.write(&call(0, 0, -1));
    game.expect("RZ00");
    game.write(&call(9, 3, 0));
    game.expect("RZ10");
    for _ in 0..2 {
        game.write(&call(1, 3, 2));
        for (question, answer) in [("RE40", "V5"), ("RE41", "V0"), ("RC50", "V6"), ("RS62", "V1"), ("RD30", "V0")] { game.expect(question); game.write(&format!("{answer}\n")); }
        game.expect("RZ50");
    }
    game.end();
    // An element that is not there, an object that is not one, and wrong answers.
    for (request, answer) in [(call(2, 3, 2), ""), (call(3, 3, 2), ""), (call(1, 3, 2), "V2\n"), (call(1, 3, 2), "x\n"), (call(1, 3, 2), "V5\nV0\nV5\n")] {
        let mut game = start();
        game.write(&request);
        game.write(answer);
        game.fails(25, "");
    }
}
