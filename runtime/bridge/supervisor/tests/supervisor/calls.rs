//! What a call looks like on both sides.
use crate::session::{Session, USUAL};

/// What Java says, what the app hears, what it answers, and what Java hears.
const CALLS: &[[&str; 4]] = &[
    ["JVM_GENERAL_CALL 0 0 0 0 0 32 0 0 0\n", "C 0 0 0 0 0 32 0 0 0\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 1 -2147483648 0 0 0 32 0 0 0\n", "C 1 -2147483648 0 0 0 32 0 0 0\n", "GENERAL_RESULT -7\n", "GENERAL_RETURN -7"],
    ["JVM_GENERAL_CALL 2 0 0 0 2 32 0 1 2\n00e9\nc3a9\n", "C 2 0 0 0 2 32 0 1 2\n00e9\nc3a9\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 2 0 0 0 1 32 0 0 0\n", "C 2 0 0 0 1 32 0 0 0\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 3 1 2 0 2 32 0 1 1\n0061\n61\nSECOND_STRING 2 1 1 1\n0061\n61\n", "C 3 1 2 0 2 32 0 1 1\n0061\n61\nSECOND_STRING 2 1 1 1\n0061\n61\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 3 1 2 0 1 32 0 0 0\nSECOND_STRING 1 0 0 0\n", "C 3 1 2 0 1 32 0 0 0\nSECOND_STRING 1 0 0 0\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 4 0 0 0 0 32 0 0 0\n", "C 4 0 0 0 0 32 0 0 0\n", "GENERAL_STRING_RESULT 3 1 3\n20ac\ne282ac\n", "GENERAL_STRING_RETURN 3 1 3\n20ac\ne282ac"],
    ["JVM_GENERAL_CALL 4 0 0 0 0 32 0 0 0\n", "C 4 0 0 0 0 32 0 0 0\n", "GENERAL_STRING_RESULT 1 0 0\n", "GENERAL_STRING_RETURN 1 0 0"],
    ["JVM_GENERAL_CALL 5 0 0 0 2 32 0 1 1\n0061\n61\n", "C 5 0 0 0 2 32 0 1 1\n0061\n61\n", "GENERAL_STRING_RESULT 2 1 1\n", "GENERAL_STRING_RETURN 2 1 1"],
    ["JVM_GENERAL_CALL 6 2 0 0 5 32 0 0 0\n00ff\n", "C 6 2 0 0 5 32 0 0 0\n00ff\n", "GENERAL_ARRAY_RESULT 0 0 2\n0102\n", "GENERAL_ARRAY_RETURN 0 0 2\n0102"],
    ["JVM_GENERAL_CALL 6 0 0 0 1 32 0 0 0\n", "C 6 0 0 0 1 32 0 0 0\n", "GENERAL_ARRAY_RESULT 0 0 0\n", "GENERAL_ARRAY_RETURN 0 0 0"],
    ["JVM_GENERAL_CALL 7 1 0 0 6 32 0 0 0\n00000001\n", "C 7 1 0 0 6 32 0 0 0\n00000001\n", "GENERAL_ARRAY_RESULT 4 2 1\n00000002\n0000000300000004\n", "GENERAL_ARRAY_RETURN 4 2 1\n00000002\n0000000300000004"],
    ["JVM_GENERAL_CALL 8 0 0 0 0 32 0 0 0\n", "C 8 0 0 0 0 32 0 0 0\n", "GENERAL_ARRAY_RESULT 3 1 0\nab\n", "GENERAL_ARRAY_RETURN 3 1 0\nab"],
    ["JVM_GENERAL_CALL 10 1 640 480 4 32 0 0 0 -5\n", "C 10 1 640 480 4 32 0 0 0 -5\n", "GENERAL_RESULT 1\n", "GENERAL_RETURN 1"],
    ["JVM_GENERAL_CALL 11 1 2 3 0 32 0 0 0 9223372036854775807\n", "C 11 1 2 3 0 32 0 0 0 9223372036854775807\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 12 0 0 0 3 0 0 0 0\n", "C 12 0 0 0 3 0 0 0 0\n", "GENERAL_RESULT 0\n", "GENERAL_RETURN 0"],
    ["JVM_GENERAL_CALL 13 0 0 0 7 32 0 0 0\n", "C 13 0 0 0 7 32 0 0 0\n", "GENERAL_RESULT 5\n", "GENERAL_RETURN 5"],
];

#[test]
fn calls_reach_the_app_and_answers_come_back() {
    let mut session = Session::begin(&USUAL);
    for [says, app_hears, app_says, hears] in CALLS {
        session.java.say(says);
        session.app().hears(app_hears);
        session.app().say(app_says);
        session.java.hears(hears);
    }
    session.close("done").succeeds();
}

#[test]
fn the_longest_text_and_array_fit() {
    let mut session = Session::begin(&USUAL);
    let text = format!("0 0 0 2 32 0 2048 6144\n{}\n{}\n", "20ac".repeat(2048), "e282ac".repeat(2048));
    let array = format!("4096 0 0 5 32 0 0 0\n{}\n", "7f".repeat(4096));
    for (id, what, answer, result) in [(2, &text, "GENERAL_RESULT 0\n".to_string(), "GENERAL_RETURN 0".to_string()),
        (6, &array, format!("GENERAL_ARRAY_RESULT 0 0 4096\n{}\n", "80".repeat(4096)), format!("GENERAL_ARRAY_RETURN 0 0 4096\n{}", "80".repeat(4096)))] {
        session.java.say(&format!("JVM_GENERAL_CALL {id} {what}"));
        session.app().hears(&format!("C {id} {what}"));
        session.app().say(&answer);
        session.java.hears(&result);
    }
    session.close("done").succeeds();
}

#[test]
fn a_reflection_call_asks_java_until_it_is_done() {
    let mut session = Session::begin(&USUAL);
    session.java.say("JVM_GENERAL_CALL 9 5 3 2 8 32 0 0 0\n");
    session.app().hears("C 9 5 3 2 8 32 0 0 0");
    for (question, answer) in [("RE40", "V5"), ("RS50", "V0"), ("RC50", "V6")] {
        session.app().say(&format!("{question}\n"));
        session.java.hears(question);
        session.java.say(&format!("{answer}\n"));
        session.app().hears(answer);
    }
    session.app().say("RZ50\n");
    session.java.hears("RZ50");
    session.close("done").succeeds();

    for (says, complaint) in [("RX00\n", "reflection command"), ("RE4\n", "reflection command"), ("", "reflection command")] {
        let mut session = Session::begin(&USUAL);
        session.java.say("JVM_GENERAL_CALL 9 5 3 2 8 32 0 0 0\n");
        session.app().hears("C 9 5 3 2 8 32 0 0 0");
        session.app().say(says);
        session.app().hang_up();
        session.fails(complaint);
    }
    for answer in ["V\n", "Vg\n", "X1\n", "V10\n", ""] {
        let mut session = Session::begin(&USUAL);
        session.java.say("JVM_GENERAL_CALL 9 5 3 2 8 32 0 0 0\n");
        session.app().say("RE40\n");
        session.java.hears("RE40");
        session.java.say(answer);
        session.java.hang_up();
        session.fails("reflection reply");
    }
    let mut session = Session::begin(&USUAL);
    session.java.say("JVM_GENERAL_CALL 9 5 3 2 8 32 0 0 0\n");
    session.app().say(&"RS00\n".repeat(65));
    session.java.say(&"V1\n".repeat(65));
    session.fails("budget exceeded");
}

#[test]
fn java_may_not_say_nonsense() {
    for (says, complaint) in [
        ("", "invalid general JNI call line"), ("JVM_GENERAL_CALL 0", "invalid general JNI call line"), ("HELLO\n", "invalid general JNI call"), ("\n", "invalid general JNI call"),
        ("JVM_GENERAL_CALL 14 0 0 0 0 32 0 0 0\n", "unadmitted JNI method"), ("JVM_GENERAL_CALL -1 0 0 0 0 32 0 0 0\n", "unadmitted JNI method"),
        ("JVM_GENERAL_CALL 0 0 0 0 0 32 0 0\n", "argument packet"), ("JVM_GENERAL_CALL 0 1 0 0 0 32 0 0 0\n", "invalid JNI argument"), ("JVM_GENERAL_CALL 12 0 0 0 3 1 0 0 0\n", "invalid JNI argument"),
        ("JVM_GENERAL_CALL 2 0 0 0 2 32 0 1 1\n0061\n6\n", "String payload"), ("JVM_GENERAL_CALL 2 0 0 0 2 32 0 1 1\n006x\n61\n", "String payload"), ("JVM_GENERAL_CALL 2 0 0 0 2 32 0 2049 2049\n", "invalid JNI argument"),
        ("JVM_GENERAL_CALL 3 1 2 0 1 32 0 0 0\nSECOND 1 0 0 0\n", "second JNI String"), ("JVM_GENERAL_CALL 3 1 2 0 1 32 0 0 0\nSECOND_STRING 2 1 1 1\n", "second JNI String"),
        ("JVM_GENERAL_CALL 6 2 0 0 5 32 0 0 0\n00\n", "array payload"), ("JVM_GENERAL_CALL 6 1 0 0 5 32 0 0 0\n00", "array payload"),
    ] {
        let mut session = Session::begin(&USUAL);
        session.java.say(says);
        session.java.hang_up();
        session.fails(complaint);
    }
}

#[test]
fn the_app_may_not_answer_nonsense() {
    for (call, answer, complaint) in [
        ("0 0 0 0 0 32 0 0 0\n", "", "invalid general JNI result line"), ("0 0 0 0 0 32 0 0 0\n", "GENERAL_RESULT 0", "invalid general JNI result line"),
        ("0 0 0 0 0 32 0 0 0\n", "GENERAL_RESULT 1\n", "invalid general JNI result"), ("1 0 0 0 0 32 0 0 0\n", "GENERAL_RESULT 2147483648\n", "invalid general JNI result"), ("1 0 0 0 0 32 0 0 0\n", "RESULT 1\n", "invalid general JNI result"),
        ("4 0 0 0 0 32 0 0 0\n", "", "String call failed"), ("4 0 0 0 0 32 0 0 0\n", "GENERAL_STRING_RESULT 2 0 0\n", "String return receipt"), ("4 0 0 0 0 32 0 0 0\n", "GENERAL_STRING_RESULT 3 1 1\n0061\n6\n", "String return payload"),
        ("8 0 0 0 0 32 0 0 0\n", "", "array call failed"), ("8 0 0 0 0 32 0 0 0\n", "GENERAL_ARRAY_RESULT 0 0 0\n", "array return receipt"), ("8 0 0 0 0 32 0 0 0\n", "GENERAL_ARRAY_RESULT 3 1 0\n0g\n", "array payload"),
    ] {
        let mut session = Session::begin(&USUAL);
        session.java.say(&format!("JVM_GENERAL_CALL {call}"));
        session.app().hears(&format!("C {call}"));
        session.app().say(answer);
        session.app().hang_up();
        session.fails(complaint);
    }
}
