//! Every shape of native method, with what the ARM64 side gets and what Java gets back.
use crate::session::Session;

/// Runs calls one after another: what Java does, what the bridge says, the answer, and what Java sees.
fn all(steps: &[(&str, &str, &str, &str)]) {
    let calls: Vec<_> = steps.iter().map(|step| step.0).collect();
    let mut session = Session::start(&calls);
    for (_, request, answer, _) in steps {
        for line in request.lines() { session.expect(line); }
        session.write(answer);
    }
    session.end(&steps.iter().map(|step| step.3).collect::<Vec<_>>());
}

#[test]
fn numbers() {
    all(&[
        ("a00", "JVM_GENERAL_CALL 0 0 0 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a00 = null"),
        ("a01", "JVM_GENERAL_CALL 1 0 0 0 0 32 0 0 0", "GENERAL_RETURN -2147483648\n", "a01 = -2147483648"),
        ("a02", "JVM_GENERAL_CALL 2 0 0 0 0 32 0 0 0", "GENERAL_RETURN 9223372036854775807\n", "a02 = 9223372036854775807"),
        ("a03", "JVM_GENERAL_CALL 3 0 0 0 0 32 0 0 0", "GENERAL_RETURN 1\n", "a03 = true"),
        ("a04 i:-5", "JVM_GENERAL_CALL 4 -5 0 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a04 = null"),
        ("a05 i:2147483647", "JVM_GENERAL_CALL 5 2147483647 0 0 0 32 0 0 0", "GENERAL_RETURN 6\n", "a05 = 6"),
        ("a06 i:-2147483648", "JVM_GENERAL_CALL 6 -2147483648 0 0 0 32 0 0 0", "GENERAL_RETURN -7\n", "a06 = -7"),
        ("a07 i:1", "JVM_GENERAL_CALL 7 1 0 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a07 = false"),
        ("a08 j:-9223372036854775808", "JVM_GENERAL_CALL 8 -9223372036854775808 0 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a08 = null"),
        ("a09 j:4294967296", "JVM_GENERAL_CALL 9 4294967296 0 0 0 32 0 0 0", "GENERAL_RETURN 2147483647\n", "a09 = 2147483647"),
        ("a10 j:3", "JVM_GENERAL_CALL 10 3 0 0 0 32 0 0 0", "GENERAL_RETURN -9223372036854775808\n", "a10 = -9223372036854775808"),
        ("a11 j:3", "JVM_GENERAL_CALL 11 3 0 0 0 32 0 0 0", "GENERAL_RETURN 1\n", "a11 = true"),
        ("a12 z:true", "JVM_GENERAL_CALL 12 1 0 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a12 = null"),
        ("a13 z:false", "JVM_GENERAL_CALL 13 0 0 0 0 32 0 0 0", "GENERAL_RETURN 9\n", "a13 = 9"),
        ("a14 z:true", "JVM_GENERAL_CALL 14 1 0 0 0 32 0 0 0", "GENERAL_RETURN 9\n", "a14 = 9"),
        ("a15 z:true", "JVM_GENERAL_CALL 15 1 0 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a15 = false"),
        ("a18 i:-1 i:2", "JVM_GENERAL_CALL 18 -1 2 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a18 = null"),
        ("a19 j:-1 j:4294967297", "JVM_GENERAL_CALL 19 -1 4294967297 0 0 32 0 0 0", "GENERAL_RETURN 0\n", "a19 = null"),
        ("a20 j:5 j:6 z:true", "JVM_GENERAL_CALL 20 5 6 1 0 32 0 0 0", "GENERAL_RETURN 0\n", "a20 = null"),
        ("a40 i:1 i:-2 i:3 i:-4", "JVM_GENERAL_CALL 40 1 -2 3 0 32 0 0 0 -4", "GENERAL_RETURN 0\n", "a40 = null"),
        ("a41 j:1 j:2 j:3 j:-9223372036854775808", "JVM_GENERAL_CALL 41 1 2 3 0 32 0 0 0 -9223372036854775808", "GENERAL_RETURN 0\n", "a41 = null"),
    ]);
}

#[test]
fn texts() {
    // A letter, no letter, one with two and one with three bytes, and both halves of an emoji.
    const TEXT: &str = "0061000000e920acd83dde00";
    let both = "\n0061000000e920acd83dde00\n61c080c3a9e282aceda0bdedb880";
    let text = |before: &str, after: &str| format!("JVM_GENERAL_CALL {before} 2 32 0 6 14{after}{both}");
    let (a16, a17, a31, a32, a33, a39) = (text("16 0 0 0", ""), text("17 7 8 0", ""), text("31 0 0 0", ""), text("32 1 2 3", ""), text("33 1 2 0", ""), text("39 0 0 0", ""));
    let call = |name: &str| format!("{name} text:{TEXT}");
    all(&[
        (&call("a16"), &a16, "GENERAL_RETURN 0\n", "a16 = null"),
        ("a16 null", "JVM_GENERAL_CALL 16 0 0 0 1 32 0 0 0", "GENERAL_RETURN 0\n", "a16 = null"),
        ("a16 text:", "JVM_GENERAL_CALL 16 0 0 0 2 32 0 0 0\n\n\n", "GENERAL_RETURN 0\n", "a16 = null"),
        (&(call("a17 i:7") + " j:8"), &a17, "GENERAL_RETURN 0\n", "a17 = null"),
        (&call("a32 j:1 j:2 j:3"), &a32, "GENERAL_RETURN 0\n", "a32 = null"),
        (&call("a33 j:1 j:2"), &a33, "GENERAL_RETURN 0\n", "a33 = null"),
        (&call("a39"), &a39, "GENERAL_RETURN 1\n", "a39 = true"),
        ("a30", "JVM_GENERAL_CALL 30 0 0 0 0 32 0 0 0", "GENERAL_STRING_RETURN 1 0 0\n", "a30 = null"),
        ("a30", "JVM_GENERAL_CALL 30 0 0 0 0 32 0 0 0", "GENERAL_STRING_RETURN 3 6 14\n0061000000e920acd83dde00\n61c080c3a9e282aceda0bdedb880\n", "a30 = text:0061000000e920acd83dde00"),
        ("a30", "JVM_GENERAL_CALL 30 0 0 0 0 32 0 0 0", "GENERAL_STRING_RETURN 4 2 3\n006100e9\n61c3a9\n", "a30 = text:006100e9"),
        ("a30", "JVM_GENERAL_CALL 30 0 0 0 0 32 0 0 0", "GENERAL_STRING_RETURN 4 0 0\n\n\n", "a30 = text:"),
        (&call("a31"), &a31, "GENERAL_STRING_RETURN 2 6 14\n", "a31 = argument 0"),
        ("a31 null", "JVM_GENERAL_CALL 31 0 0 0 1 32 0 0 0", "GENERAL_STRING_RETURN 3 1 1\n0062\n62\n", "a31 = text:0062"),
        ("a34 i:1 text:0061 text:00e9 j:2", "JVM_GENERAL_CALL 34 1 2 0 2 32 0 1 1\n0061\n61\nSECOND_STRING 2 0 1 2\n00e9\nc3a9", "GENERAL_RETURN 0\n", "a34 = null"),
        ("a34 i:1 text:0061 last j:2", "JVM_GENERAL_CALL 34 1 2 0 2 32 0 1 1\n0061\n61\nSECOND_STRING 2 1 1 1\n0061\n61", "GENERAL_RETURN 0\n", "a34 = null"),
        ("a34 i:1 null text:0061 j:2", "JVM_GENERAL_CALL 34 1 2 0 1 32 0 0 0\nSECOND_STRING 2 0 1 1\n0061\n61", "GENERAL_RETURN 0\n", "a34 = null"),
        ("a34 i:1 null null j:2", "JVM_GENERAL_CALL 34 1 2 0 1 32 0 0 0\nSECOND_STRING 1 0 0 0", "GENERAL_RETURN 0\n", "a34 = null"),
    ]);
}

#[test]
fn long_texts() {
    let mut session = Session::start(&["a16 long:2048", "a31 long:2048"]);
    let (units, bytes) = ("0078".repeat(2048), "78".repeat(2048));
    for (id, answer) in [(16, "GENERAL_RETURN 0\n".into()), (31, format!("GENERAL_STRING_RETURN 3 2048 6144\n{}\n{}\n", "20ac".repeat(2048), "e282ac".repeat(2048)))] {
        for line in [&format!("JVM_GENERAL_CALL {id} 0 0 0 2 32 0 2048 2048"), &units, &bytes] { session.expect(line); }
        session.write(&answer);
    }
    session.end(&["a16 = null", &format!("a31 = text:{}", "20ac".repeat(2048))]);
}

#[test]
fn arrays() {
    all(&[
        ("a23 bytes:3", "JVM_GENERAL_CALL 23 3 0 0 5 32 0 0 0\n0064c8", "GENERAL_ARRAY_RETURN 0 0 3\nff007f\n", "a23 = null, now [-1, 0, 127]"),
        ("a23 bytes:0", "JVM_GENERAL_CALL 23 0 0 0 5 32 0 0 0\n\n", "GENERAL_ARRAY_RETURN 0 0 0\n\n", "a23 = null, now []"),
        ("a23 null", "JVM_GENERAL_CALL 23 0 0 0 1 32 0 0 0", "GENERAL_ARRAY_RETURN 0 0 0\n", "a23 = null"),
        ("a24 ints:2", "JVM_GENERAL_CALL 24 2 0 0 6 32 0 0 0\n00000000fff0bdc0", "GENERAL_ARRAY_RETURN 0 0 2\n800000007fffffff\n", "a24 = null, now [-2147483648, 2147483647]"),
        ("a25", "JVM_GENERAL_CALL 25 0 0 0 0 32 0 0 0", "GENERAL_ARRAY_RETURN 3 2 0\n8001\n", "a25 = [-128, 1]"),
        ("a25", "JVM_GENERAL_CALL 25 0 0 0 0 32 0 0 0", "GENERAL_ARRAY_RETURN 1 0 0\n", "a25 = null"),
        ("a25", "JVM_GENERAL_CALL 25 0 0 0 0 32 0 0 0", "GENERAL_ARRAY_RETURN 3 0 0\n\n", "a25 = []"),
        ("a26", "JVM_GENERAL_CALL 26 0 0 0 0 32 0 0 0", "GENERAL_ARRAY_RETURN 4 1 0\nffffffff\n", "a26 = [-1]"),
        ("a27 bytes:2", "JVM_GENERAL_CALL 27 2 0 0 5 32 0 0 0\n0064", "GENERAL_ARRAY_RETURN 2 2 2\n0102\n", "a27 = argument 0, now [1, 2]"),
        ("a28 ints:1", "JVM_GENERAL_CALL 28 1 0 0 6 32 0 0 0\n00000000", "GENERAL_ARRAY_RETURN 4 2 1\n00000007\n0000000500000006\n", "a28 = [5, 6], now [7]"),
        ("a28 null", "JVM_GENERAL_CALL 28 0 0 0 1 32 0 0 0", "GENERAL_ARRAY_RETURN 4 1 0\n00000005\n", "a28 = [5]"),
    ]);
}

#[test]
fn objects() {
    all(&[
        ("a21 null", "JVM_GENERAL_CALL 21 0 0 0 1 32 0 0 0", "GENERAL_RETURN 0\n", "a21 = null"),
        ("a21 self", "JVM_GENERAL_CALL 21 0 0 0 3 0 1 0 0", "GENERAL_RETURN 0\n", "a21 = null"),
        ("a21 new:game.Natives", "JVM_GENERAL_CALL 21 0 0 0 3 0 0 0 0", "GENERAL_RETURN 0\n", "a21 = null"),
        ("a21 new:game.Other", "JVM_GENERAL_CALL 21 0 0 0 3 1 0 0 0", "GENERAL_RETURN 0\n", "a21 = null"),
        ("a44 new:game.Token", "JVM_GENERAL_CALL 44 0 0 0 3 2 0 0 0", "GENERAL_RETURN 0\n", "a44 = null"),
        ("a44 null", "JVM_GENERAL_CALL 44 0 0 0 1 32 0 0 0", "GENERAL_RETURN 0\n", "a44 = null"),
        ("a45 new:game.Other", "JVM_GENERAL_CALL 45 0 0 0 3 1 0 0 0", "GENERAL_RETURN 1\n", "a45 = true"),
        ("a35 activity", "JVM_GENERAL_CALL 35 0 0 0 7 32 0 0 0", "GENERAL_RETURN 0\n", "a35 = null"),
        ("a29 assets", "JVM_GENERAL_CALL 29 0 0 0 7 32 0 0 0", "GENERAL_RETURN -3\n", "a29 = -3"),
        ("a43 assets", "JVM_GENERAL_CALL 43 0 0 0 7 32 0 0 0", "GENERAL_RETURN 0\n", "a43 = null"),
        ("a22 surface", "JVM_GENERAL_CALL 22 1 640 480 4 32 0 0 0", "GENERAL_RETURN 8\n", "a22 = 8"),
        ("a36 surface", "JVM_GENERAL_CALL 36 1 640 480 4 32 0 0 0", "GENERAL_RETURN 0\n", "a36 = null"),
        ("a37 i:-2 surface", "JVM_GENERAL_CALL 37 1 640 480 4 32 0 0 0 -2", "GENERAL_RETURN 0\n", "a37 = null"),
        ("a38 i:0 surface", "JVM_GENERAL_CALL 38 1 640 480 4 32 0 0 0 0", "GENERAL_RETURN 1\n", "a38 = true"),
    ]);
}

/// What Java does, what the bridge says, questions with their answers, the end, and what Java sees.
type Step = (&'static str, &'static str, &'static [(&'static str, &'static str)], &'static str, &'static str);

#[test]
fn reflection() {
    // The ARM64 side may look at what it got: 1 is the receiver, 2 the class, 3 the method, 4 the array.
    let steps: [Step; 4] = [
        ("a42 j:-9 class method objects:3", "JVM_GENERAL_CALL 42 -9 3 3 8 32 0 0 0",
            &[("RE40", "V5"), ("RE41", "V0"), ("RE42", "V6"), ("RS65", "V0"), ("RS66", "V1"), ("RC50", "V7"), ("RS72", "V1"), ("RS00", "V1"), ("RD60", "V0")], "RZ50\n", "a42 = text:006f0062006a00650063007400200030"),
        ("a42 j:0 null null null", "JVM_GENERAL_CALL 42 0 0 -1 8 32 0 0 0", &[("RS00", "V1")], "RZ00\n", "a42 = null"),
        ("a42 j:0 class null objects:0", "JVM_GENERAL_CALL 42 0 1 0 8 32 0 0 0", &[], "RZ40\n", "a42 = argument 3"),
        ("a42 j:0 null method objects:16", "JVM_GENERAL_CALL 42 0 2 16 8 32 0 0 0", &[("RE4f", "V5")], "RZ30\n", "a42 = argument 2"),
    ];
    let mut session = Session::start(&steps.each_ref().map(|step| step.0));
    for (_, request, questions, end, _) in &steps {
        session.expect(request);
        for (question, answer) in *questions { session.write(&format!("{question}\n")); session.expect(answer); }
        session.write(end);
    }
    session.end(&steps.each_ref().map(|step| step.4));
}

#[test]
fn a_session_ends() {
    let mut session = Session::start(&["a00", "gc", "a30", "finish"]);
    session.expect("JVM_GENERAL_CALL 0 0 0 0 0 32 0 0 0");
    session.write("GENERAL_RETURN 0\n");
    session.expect("JVM_GENERAL_CALL 30 0 0 0 0 32 0 0 0");
    session.write("GENERAL_STRING_RETURN 1 0 0\n");
    session.expect("JVM_DONE");
    session.write("INSTALLED_ACK\n");
    session.end(&["a00 = null", "a30 = null", "finished"]);
}
