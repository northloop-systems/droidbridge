//! What the Java side may and may not say.
use crate::session::{Session, Setup};
use std::fs;

const PLAN: &str = "2 4\norg/example/Game\ncom/unity3d/player/UnityPlayer\n0 S check (Ljava/lang/String;)V\n1 I nativeRender ()Z\n1 I initJni (Landroid/content/Context;)V\n1 I nativeRecreateGfxState (ILandroid/view/Surface;)V\n";

#[test]
fn a_bad_start_ends_the_game() {
    for (lines, code) in [("99\n", 9), ("x\n", 9), ("11\n0 0\n", 20), ("11\n1 1\nNoSlash\n0 S check ()V\n", 20), ("4\n1 1\norg/example/Game\n0 I draw (Landroid/view/Surface;)I\n", 20)] {
        let mut game = Setup::new().raw(lines);
        assert_eq!(game.status().code(), Some(code), "{lines:?}: {}", game.errors());
    }
    let mut game = Setup::new().raw(&format!("11\n{PLAN}"));
    game.expect("GENERAL_READY");
    game.write("STOP\n");
    game.fails(24, "");
}

#[test]
fn a_game_must_have_what_it_declared() {
    // The pretend game registers no such method.
    Setup::new().raw("11\n1 1\norg/example/Game\n0 S other (Ljava/lang/String;)V\n").fails(0, "failure 223");
}

#[test]
fn missing_libraries_are_noticed() {
    for (name, code) in [("libandroid.so", 26), ("libOpenSLES.so", 28), ("libddb_admitted_module.so", 21)] {
        let setup = Setup::new();
        fs::remove_file(setup.at("fixture").join(name)).unwrap();
        setup.raw(&format!("11\n{PLAN}")).fails(code, "");
    }
}

#[test]
fn a_bad_call_ends_the_game() {
    let good = Session::request("frames");
    for request in ["C 9 0 0 0 0 32 0 0 0\n", "C 1 5 0 0 0 32 0 0 0\n", "D 1\n", "C 1\n", "C 1 0 0 0 0 32 0 0 0 4\n", "C 0 0 0 0 2 32 0 1 1\nzz\n61\n", "C 0 0 0 0 2 32 0 1 1\n0061\n\n", "\n", &good.replace("C 0", "C 1")] {
        let mut game = Setup::new().start();
        game.write(request);
        game.fails(25, "");
    }
}

#[test]
fn a_session_can_be_long() {
    let mut game = Setup::new().start();
    // References of the first calls are used again after 1024.
    for i in 0..3000 { if i % 100 == 0 { game.say("names"); } else { game.frame(); } }
    game.end();
}

#[test]
fn a_crash_of_the_game_is_seen() {
    let mut game = Setup::new().start();
    game.write(&Session::request("crash"));
    let status = game.status();
    assert!(!status.success() && game.errors().contains("as asked"), "{status}");
}
