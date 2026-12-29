//! What the game gets from Java.
use crate::session::Setup;

#[test]
fn text_survives_every_way() {
    let mut game = Setup::new().start();
    game.say("text");
    game.draw("conversion");
    game.end();
}

#[test]
fn arrays_are_given_back() {
    let mut game = Setup::new().start();
    for _ in 0..3 { game.draw("arrays"); }
    game.end();
}

#[test]
fn an_app_knows_its_own_names() {
    let mut game = Setup::new().start();
    game.say("names");
    game.end();
}

#[test]
fn threads_attach_themselves() {
    let mut game = Setup::new().start();
    for _ in 0..3 { game.say("worker"); }
    game.end();
}

#[test]
fn refreshes_keep_coming() {
    let mut game = Setup::new().start();
    for _ in 0..3 { game.say("frames"); game.frame(); }
    game.end();
}

#[test]
fn asset_packs_are_answered_in_a_frame() {
    let mut game = Setup::new().start();
    game.say("packs one two three four five");
    assert!(game.seen().is_empty());
    game.frame();
    // There is room for four at a time.
    assert_eq!(game.seen(), ["pack one 0 -2", "pack two 0 -2", "pack three 0 -2", "pack four 0 -2"]);
    assert!(game.errors().contains("asset pack state queue full"));
    game.end();
}

#[test]
fn certificates_come_from_the_system() {
    let mut game = Setup::new().certificates("# A comment\n-----BEGIN CERTIFICATE-----\nZmly\nc3Q=\n-----END CERTIFICATE-----\n\nSecond\n-----BEGIN CERTIFICATE-----\nc2Vjb25k\n-----END CERTIFICATE-----\n").start();
    for _ in 0..2 {
        game.say("certificates");
        assert_eq!(game.seen(), ["certificate first", "certificate second"]);
    }
    game.end();
    let mut game = Setup::new().start();
    game.say("certificates");
    assert!(game.seen().is_empty());
    game.end();
}

#[test]
fn a_surface_reaches_the_game() {
    let mut game = Setup::new().start();
    game.surface(1280, 720);
    game.surface(800, 600);
    assert_eq!(game.seen(), ["window 1 1280x720", "surface 5 true", "window 2 800x600", "surface 5 true"]);
    let frames: Vec<u32> = std::fs::read(game.at("frames")).unwrap().chunks(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    assert_eq!(frames, [15, 1, 1, 1280, 720, 0, 15, 1, 2, 800, 600, 0]);
    game.end();
}
