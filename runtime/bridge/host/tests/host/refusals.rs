//! What the app or the ARM64 side may not do. A bad call must never go on with a wrong result.
use crate::session::{declarations, each, Session, SHAPES};
use std::fs;

#[test]
fn arguments_that_cannot_be_passed() {
    each(&[
        ("a16 long:2049", "String argument"), ("a34 i:1 null long:2049 j:0", "second String argument"),
        ("a23 bytes:4097", "array argument"), ("a24 ints:1025", "array argument"),
        ("a21 class", "object argument"), ("a21 new:game.Token", "object argument"), ("a21 new:game.Sub", "object argument"),
        ("a22 null", "Surface argument"), ("a22 invalid", "Surface argument"), ("a38 i:1 invalid", "Surface argument"),
        ("a29 null", "AssetManager argument"), ("a29 stranger", "AssetManager argument"),
        ("a43 stranger", "AssetManager argument"),
        ("a35 null", "Context argument"), ("a35 visitor", "Context argument"),
        ("a42 j:0 class method objects:17", "exceeds argument bound"),
        ("a01 subclass", ""), ("thread a00", ""),
    ], |(call, complaint)| Session::start(&[call]).aborts(complaint));
}

#[test]
fn answers_that_make_no_sense() {
    let cases = [
        ("a00", 1, &["GENERAL_RETURN 1\n", "GENERAL_RETURN\n", "GENERAL_RETURN 0", "RETURN 0\n", "GENERAL_RETURN x\n", "", "\n"][..]),
        ("a01", 1, &["GENERAL_RETURN 2147483648\n"]), ("a03", 1, &["GENERAL_RETURN 2\n", "GENERAL_RETURN -1\n"]),
        ("a30", 1, &["GENERAL_STRING_RETURN 2 0 0\n", "GENERAL_STRING_RETURN 5 0 0\n", "GENERAL_STRING_RETURN 3 1 1\n0061\n62\n", "GENERAL_STRING_RETURN 3 1 1\n0061\n61", "GENERAL_STRING_RETURN 3 1 1\n006\n61\n",
            "GENERAL_STRING_RETURN 3 1 1\n006g\n61\n", "GENERAL_STRING_RETURN 3 2049 2049\n", "GENERAL_STRING_RETURN 3 1 4\n0061\n61616161\n", "GENERAL_RETURN 0\n"]),
        ("a31 null", 1, &["GENERAL_STRING_RETURN 2 0 0\n"]), ("a31 text:0061", 3, &["GENERAL_STRING_RETURN 2 2 2\n"]),
        ("a23 bytes:1", 2, &["GENERAL_ARRAY_RETURN 0 0 2\n0000\n", "GENERAL_ARRAY_RETURN 1 0 1\n00\n", "GENERAL_ARRAY_RETURN 0 0 1\n0\n", "GENERAL_ARRAY_RETURN 0 0 1\n0g\n", "GENERAL_RETURN 0\n"]),
        ("a25", 1, &["GENERAL_ARRAY_RETURN 0 0 0\n", "GENERAL_ARRAY_RETURN 2 0 0\n", "GENERAL_ARRAY_RETURN 4 0 0\n\n", "GENERAL_ARRAY_RETURN 3 4097 0\n", "GENERAL_ARRAY_RETURN 3 1 0\n00"]),
        ("a28 null", 1, &["GENERAL_ARRAY_RETURN 2 0 0\n"]),
        ("a42 j:0 null null objects:2", 1, &["RE42\n", "RC20\n", "RS50\n", "RS05\n", "RX00\n", "RE4\n", "", "GENERAL_RETURN 0\n", "RZ20\n"]),
    ];
    let all: Vec<_> = cases.iter().flat_map(|(call, lines, answers)| answers.iter().map(move |answer| (*call, *lines, *answer))).collect();
    each(&all, |(call, lines, answer)| {
        let mut session = Session::start(&[call]);
        for _ in 0..*lines { session.line(); }
        session.write(answer);
        session.aborts("");
    });
}

#[test]
fn questions_have_a_limit() {
    // There are 16 places for objects, and 64 steps.
    for (question, times) in [("RE40\n", 11), ("RS00\n", 64)] {
        let mut session = Session::start(&["a42 j:0 null null objects:2"]);
        session.line();
        for _ in 0..times { session.write(question); session.line(); }
        session.write(question);
        session.aborts("");
    }
}

#[test]
fn what_a_call_uses_must_stay() {
    for (call, answer, complaint) in [("a22 surface", "GENERAL_RETURN 1\n", "Surface changed or retired"), ("a29 assets", "GENERAL_RETURN 1\n", "retired during native call"), ("a35 activity", "GENERAL_RETURN 0\n", "retired during native call")] {
        let mut session = Session::start(&["release-after FOLDER/sign", call]);
        session.line();
        fs::write(session.folder.path().join("sign"), "").unwrap();
        session.sees("released");
        session.write(answer);
        session.aborts(complaint);
    }
}

#[test]
fn a_session_that_does_not_begin() {
    for (first, second) in [("NO\n", ""), ("", ""), ("REGISTER_GENERAL\n", "NO\n"), ("REGISTER_GENERAL\n", "")] {
        let mut session = Session::new(&declarations(), &["a00"]);
        session.plan();
        session.write(first);
        if first.starts_with("REG") { session.expect("GENERAL_BOUND"); session.write(second); }
        session.throws("admitted multi-class native registration failed");
    }
}

#[test]
fn a_session_that_does_not_end() {
    let mut session = Session::start(&["finish"]);
    session.expect("JVM_DONE");
    session.write("NO\n");
    session.throws("installed native session did not finish");
    // Nothing can be called or ended after the end.
    for (last, aborts) in [("a00", true), ("finish", false)] {
        let mut session = Session::start(&["finish", last]);
        session.expect("JVM_DONE");
        session.write("INSTALLED_ACK\n");
        if aborts { session.throws("UnsatisfiedLinkError"); } else { session.throws("installed native session did not finish"); }
    }
    // Another thread than the one that began the session has nothing to end.
    let mut other = Session::start(&["thread finish"]);
    other.sees("installed native session did not finish");
}

#[test]
fn declarations_must_be_right() {
    let all = declarations();
    let last = "game/Other\town\t()V\tI\n";
    each(&[
        (String::new(), "inventory size"), (all.clone() + last, "inventory size"), 
        (all.clone() + "game/Token\tmissing\t()V\tI\n", "inventory mismatch"), (all.replace("a00\t()V\tS", "a00\t()V\tI"), "inventory mismatch"), (all.replace("a00\t()V\tS", "a00\t(F)V\tS"), "unsupported native declaration"),
        (all.replace("a00\t()V\tS", "a00\t()V"), "unsupported native declaration"), (all.replace("game/Other\t", "Other\t"), "unsupported native declaration"),
        ("java/lang/Object\thashCode\t()I\tI\n".into(), "escaped admitted loader"), ("game/None\ta\t()V\tI\n".into(), "ClassNotFoundException"),
        ((0..129).map(|i| format!("game/Natives\ta{i}\t()V\tI\n")).collect(), "inventory size"), ("x".repeat(32769), "inventory budget"),
    ], |(text, complaint)| Session::new(text, &[]).throws(complaint));
}

#[test]
fn java_and_the_bridge_know_the_same_shapes() {
    // In both directions: this list is the one that Java accepts, and the bridge has a number for each.
    let source = include_str!("../../../../android/api/ddb/runtime/NativeBootstrap.java");
    let body = source.split("supportedDescriptor(String signature) {").nth(1).unwrap().split("return true;\n            default").next().unwrap();
    let mut java: Vec<_> = body.split("case \"").skip(1).map(|part| part.split('"').next().unwrap()).collect();
    let mut ours: Vec<_> = SHAPES[16..44].to_vec();
    java.sort_unstable();
    ours.sort_unstable();
    assert_eq!(java, ours);
}
