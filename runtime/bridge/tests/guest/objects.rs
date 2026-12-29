//! What the game may do with Java objects, and what ends the session.
use crate::session::Setup;
use std::fs;

const CERTIFICATES: &str = "-----BEGIN CERTIFICATE-----\nZmlyc3Q=\n-----END CERTIFICATE-----\n";

#[test]
fn classes_and_members_are_found() {
    let mut game = Setup::new().start();
    game.say("classes");
    game.say("epic");
    game.end();
}
#[test]
fn references_live_as_long_as_they_should() {
    let mut game = Setup::new().start();
    for _ in 0..3 { game.draw("references"); }
    game.end();
}
#[test]
fn play_games_is_there_without_an_account() {
    let mut game = Setup::new().start();
    game.say("games");
    game.frame();
    // One of the three for a task that is done, two for one that failed, and as many of the others as there is room for.
    let seen = game.seen();
    assert_eq!(seen[..4], ["told 1 onSuccess", "told 1 onComplete", "told 1 onFailure", "told 1 onComplete"]);
    assert!(seen.len() == 16 && seen[4..].iter().all(|s| s == "told 2 onComplete"), "{seen:?}");
    assert!(game.errors().contains("too many callbacks"));
    game.end();
}
#[test]
fn a_thread_has_what_it_needs() {
    let mut game = Setup::new().certificates(CERTIFICATES).start();
    game.say("own-thread");
    assert_eq!(game.seen(), ["certificate first"]);
    game.end();
}
#[test]
fn there_is_room_for_64_threads() {
    let mut game = Setup::new().start();
    game.say("many-threads");
    game.end();
}

#[test]
fn what_is_wrong_ends_the_game() {
    for (what, complaint) in [("a global of nothing", "a global reference to an unknown object"), ("a local of nothing", "DeleteLocalRef"), ("the length of nothing", "GetArrayLength"),
        ("a string of nothing", "a string that"), ("a part of nothing", "a part of an array"), ("an array outside a frame", "a new array"), ("another thread", "on another thread")] {
        let mut game = Setup::new().start();
        game.write(&crate::session::Session::request(&format!("refuse {what}")));
        game.fails(25, complaint);
    }
    for (what, complaint) in [("a fatal error", "as the game says"), ("an exception", "pending bridge failure")] {
        let mut game = Setup::new().start();
        game.write(&crate::session::Session::request(&format!("refuse {what}")));
        game.fails(87, complaint);
    }
}

#[test]
fn diagnostics_are_written_when_asked_for() {
    let setup = Setup::new().file("live/verbose", "").file("live/dump", "");
    for name in ["libEOSSDK.so", "libil2cpp.so"] { fs::hard_link(setup.at("fixture/libddb_admitted_module.so"), setup.at("fixture").join(name)).unwrap(); }
    let mut game = setup.raw(crate::protocol::PLAN);
    game.begin();
    for _ in 0..20 { game.frame(); }
    let seen = game.seen();
    assert!(seen[0] == "started again" && seen.contains(&"log level 2147483647 500".into()), "{seen:?}");
    assert_eq!(fs::read_to_string(game.at("save/il2cpp.txt")).unwrap(), "# Game.dll\nC Outer\nM 16 Update\nF 18 speed\nC Outer/Inner\nM 16 Update\nF 18 speed\n");
    assert!(game.errors().contains("gamepads: 2"));
    game.end();
}
