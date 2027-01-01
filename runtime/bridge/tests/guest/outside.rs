//! What reaches out of the game: sound, patches, sign-in and saved keys.
use crate::session::{Session, Setup};
use std::{fs::{self, File}, io::Read};

#[test]
fn sound_comes_in_whole_blocks() {
    let mut game = Setup::new().pipe("live/audio").start();
    let mut from = File::options().read(true).write(true).open(game.at("live/audio")).unwrap();
    // 48 kHz, 32 frames in a block, mixing, two channels.
    game.say("sound 48000 32 0 1 2");
    for _ in 0..50 {
        let mut head = [0; 12];
        from.read_exact(&mut head).unwrap();
        assert_eq!([0, 4, 8].map(|i| u32::from_le_bytes(head[i..i + 4].try_into().unwrap())), [48000, 2, 128]);
        let mut samples = [0; 128];
        from.read_exact(&mut samples).unwrap();
        assert!(samples.iter().enumerate().all(|(i, s)| *s == i as u8));
    }
    game.say("silence");
    // Stopping twice, starting twice and a mixer that is not ready do no harm.
    for command in ["silence", "sound 48000 32 0 0 2", "sound 48000 0 0 1 2", "sound 48000 100000 0 1 2", "silence"] { game.say(command); }
    game.end();
}

#[test]
fn a_game_without_a_player_is_silent() {
    let mut game = Setup::new().start();
    game.say("no-sound");
    game.end();
}

/// A session with the patch, after its first frame.
fn patched(setup: Setup) -> Session {
    let mut game = setup.patched().pipe("live/output").file("live/option-fast", "").start();
    game.frame();
    assert_eq!(game.seen(), ["patch 1 true false false false", "options 1 0 0", "first patched frame"]);
    assert!(game.errors().contains("hello from the patch\n") && game.errors().contains("the app's patch is loaded"));
    game
}

#[test]
fn a_patch_sees_keys_and_the_window() {
    let mut game = patched(Setup::new());
    game.press(131, '\0'); // The patch takes this.
    game.press(29, 'a');
    game.say(&format!("event 32 {} {}", 1920, 1080));
    game.frame();
    let seen = game.seen();
    assert_eq!(seen[0], "patch key 131 0x0 0");
    assert!(seen[1].starts_with("key up 131"), "{seen:?}");
    assert_eq!(seen[2], "patch key 29 0x0 0");
    assert_eq!(seen[5..], ["resized 1920x1080", "patch resize 1920x1080"]);
    game.end();
}

#[test]
fn a_patch_can_keep_a_field_open_or_close_it() {
    let mut game = patched(Setup::new());
    game.say("field 0 0 0 text");
    game.press(66, '\n');
    for _ in 0..4 { game.frame(); }
    let submit = |seen: &[String]| seen.iter().filter(|s| *s == "patch submit").count();
    let seen = game.seen();
    assert!(submit(&seen) == 1 && !seen.contains(&"field closed".into()), "{seen:?}");
    game.press(66, '\n');
    for _ in 0..4 { game.frame(); }
    let seen = game.seen();
    assert!(submit(&seen) == 1 && seen.contains(&"field closed".into()), "{seen:?}");
    // It takes Escape with a certain key held, and the field closes all the same.
    game.say("field 0 0 0 text");
    game.press(111 | 1 << 16, '\0');
    game.frame();
    let seen = game.seen();
    assert!(seen.contains(&"patch key 111 0x1 1".into()) && seen.contains(&"field canceled".into()), "{seen:?}");
    game.end();
}

#[test]
fn a_patch_speaks_to_its_launcher() {
    let mut game = Setup::new().patched().pipe("live/output").start();
    let mut from = File::options().read(true).write(true).open(game.at("live/output")).unwrap();
    for _ in 0..3 { game.frame(); }
    let mut said = [0; 8];
    from.read_exact(&mut said).unwrap();
    assert_eq!(&said, b"one\ntwo\n");
    game.end();
}

#[test]
fn a_patch_that_does_not_start_is_left_out() {
    let mut game = Setup::new().patched().file("live/option-broken", "").start();
    game.frame();
    game.press(131, '\0');
    game.frame();
    let seen = game.seen();
    assert!(seen.last().unwrap().starts_with("key up 131") && !seen.iter().any(|s| s.starts_with("patch key")), "{seen:?}");
    assert!(game.errors().contains("the app's patch does not load"));
    game.end();
}

#[test]
fn an_account_is_given_when_there_is_one() {
    let mut game = Setup::new().start();
    game.say("sign-in");
    assert!(game.seen().is_empty());
    game.frame();
    assert_eq!(game.seen(), ["signed in none none"]);
    fs::write(game.at("live/google"), "id_token=secret\nemail=someone@example.org\n").unwrap();
    game.say("sign-in");
    for _ in 0..2 { game.frame(); }
    assert_eq!(game.seen(), ["signed in secret someone@example.org"]);
    assert!(!game.errors().contains("someone@example.org") && !game.errors().contains("secret"), "it is private");
    game.end();
}

#[test]
fn saved_keys_survive_a_restart() {
    let mut game = Setup::new().start();
    for command in ["keychain account", "keychain account=first", "keychain other=é", "keychain account=second", "keychain account"] { game.say(command); }
    assert_eq!(game.seen(), ["read \"\"", "wrote 1", "wrote 1", "wrote 1", "read \"second\""]);
    let saved = fs::read_to_string(game.at("save/.ddb-keychain")).unwrap();
    assert_eq!(saved, "account\0second\0other\0é\0");
    game.end();
    let mut game = Setup::new().file("save/.ddb-keychain", &saved).start();
    for command in ["keychain account", "keychain other", "keychain nothing"] { game.say(command); }
    assert_eq!(game.seen(), ["read \"second\"", "read \"é\"", "read \"\""]);
    game.end();
}

#[test]
fn each_save_is_a_device_of_its_own() {
    let id = |save: &str| {
        let mut game = Setup::new().file("save/.ddb-keychain", save).start();
        for _ in 0..2 { game.say("device"); }
        let (seen, kept) = (game.seen(), fs::read_to_string(game.at("save/.ddb-keychain")).unwrap());
        game.end();
        assert_eq!(seen[0], seen[1]);
        (seen[0].strip_prefix("device ").unwrap().to_owned(), kept)
    };
    let (first, save) = id("account\0first\0");
    assert!(first.len() == 16 && first.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "{first}");
    assert_eq!(save, format!("account\0first\0droidbridge.android_id\0{first}\0"));
    assert_eq!(id(&save), (first.clone(), save));
    assert_ne!(id("").0, first);
}
