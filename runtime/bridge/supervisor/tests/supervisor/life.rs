//! How a session begins and ends.
use crate::session::{finish, supervisor, Options, Session, PLAN, USUAL};
use std::fs;

fn one_call(session: &mut Session) {
    session.java.say("JVM_GENERAL_CALL 0 0 0 0 0 32 0 0 0\n");
    session.app().hears("C 0 0 0 0 0 32 0 0 0");
    session.app().say("GENERAL_RESULT 0\n");
    session.java.hears("GENERAL_RETURN 0");
}

#[test]
fn an_app_that_closes_by_itself_is_no_failure() {
    let mut session = Session::begin(&USUAL);
    one_call(&mut session);
    let session = session.close("the result");
    // Neither has the other's pipes.
    assert_eq!(session.errors().matches("pipes [3, 4]\n").count(), 2, "{}", session.errors());
    assert_eq!(session.succeeds(), "the result");
}

#[test]
fn a_bad_beginning() {
    for (says, complaint) in [("", "JVM_GENERAL"), ("HELLO\n", "HELLO"), ("JVM_GENERAL\n1 1\n", "declaration plan"), ("JVM_GENERAL\n1 1\ngame/A\n0 S a (F)V\n", "declaration plan"), ("JVM_GENERAL\n0 0\n", "declaration plan")] {
        let mut session = Session::new(&USUAL);
        session.java.say(says);
        session.java.hang_up();
        session.fails(complaint);
    }
    let mut session = Session::new(&USUAL);
    session.java.say(&format!("JVM_GENERAL\n{PLAN}"));
    session.app().hears(PLAN);
    session.app().hang_up();
    session.fails("JNI_OnLoad registration not accepted");
    let mut session = Session::new(&USUAL);
    session.java.say(&format!("JVM_GENERAL\n{PLAN}"));
    session.app().say("GENERAL_READY\n");
    session.java.hears("REGISTER_GENERAL");
    session.java.hang_up();
    session.fails("GENERAL_BOUND");
}

#[test]
fn a_bad_end() {
    let mut session = Session::begin(&USUAL);
    session.java.say("JVM_DONE\n");
    session.fails("no multi-class native call");

    let mut session = Session::begin(&USUAL);
    one_call(&mut session);
    session.java.say("JVM_DONE\n");
    session.app().hears("END");
    session.app().say("ASSET_END_ACK\n");
    session.app().hang_up();
    session.fails("GENERAL_END");

    for (extra, app_code) in [("more", "0"), ("", "3")] {
        let mut session = Session::begin(&Options { app_code, ..USUAL });
        one_call(&mut session);
        session.java.say("JVM_DONE\n");
        session.app().hears("END");
        session.app().say(&format!("ASSET_END_ACK\nGENERAL_END\n{extra}"));
        session.app().hang_up();
        session.fails("did not finish cleanly");
    }
    for (java_code, result) in [("1", "result".to_string()), ("0", String::new()), ("0", "x".repeat(4097))] {
        let mut session = Session::begin(&Options { java_code, ..USUAL });
        one_call(&mut session);
        session.close(&result).fails("did not complete");
    }
}

#[test]
fn wrong_arguments_and_pipes() {
    let folder = tempfile::tempdir().unwrap();
    let fails = |arguments: &[&str], pipes: &[i32], complaint: &str| {
        let status = finish(&mut supervisor(folder.path(), arguments, pipes));
        let errors = fs::read_to_string(folder.path().join("errors")).unwrap();
        assert!(status.code() == Some(1) && errors.contains(complaint), "{status}, {complaint:?} is not in:\n{errors}");
    };
    let good = ["true", "--", "true"];
    for arguments in [&[][..], &good[..1], &["true", "--", "true", "--"]] { fails(arguments, &[0, 1, 2, 3], "Usage: supervisor"); }
    fails(&["--", "true"], &[0, 1, 2, 3], "empty command");
    fails(&["/missing", "--", "true"], &[0, 1, 2, 3], "No such file");
    fails(&good, &[1, 0, 2, 3], "direction mismatch");
    fails(&good, &[0, 1, 0, 3], "alias");
}
