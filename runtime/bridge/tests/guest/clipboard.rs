//! Copying and pasting, with the test as the window.
use crate::session::{Session, Setup};
use std::{fs::File, io::{Read, Write}, sync::{Arc, Mutex}, thread};

const READ: u32 = u32::MAX;
const CTRL: u32 = 0x1000 << 16;
const COPY: u32 = 31 | CTRL;
const CUT: u32 = 52 | CTRL;
const PASTE: u32 = 50 | CTRL;

fn setup() -> Setup { Setup::new().pipe("live/clipboard").pipe("live/clipboard-answer") }
/// A desktop with this in its clipboard. Before each true answer comes a late one.
fn desktop(game: &Session, text: &str) -> Arc<Mutex<String>> {
    let held = Arc::new(Mutex::new(String::from(text)));
    let open = |name: &str| File::options().read(true).write(true).open(game.at(name)).unwrap();
    let (mut from, mut to, clipboard) = (open("live/clipboard"), open("live/clipboard-answer"), held.clone());
    thread::spawn(move || loop {
        let mut head = [0; 8];
        if from.read_exact(&mut head).is_err() { return; }
        let [serial, kind] = [0, 4].map(|i| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()));
        if kind == READ {
            let text = clipboard.lock().unwrap().clone();
            let mut answer = Vec::new();
            for (serial, text) in [(serial.wrapping_sub(1), "late"), (serial, &text)] { answer.extend(serial.to_le_bytes()); answer.extend((text.len() as u32).to_le_bytes()); answer.extend(text.as_bytes()); }
            // In two pieces.
            let (one, two) = answer.split_at(answer.len() - 1);
            to.write_all(one).unwrap();
            thread::sleep(std::time::Duration::from_millis(5));
            to.write_all(two).unwrap();
        } else {
            let mut text = vec![0; kind as usize];
            from.read_exact(&mut text).unwrap();
            *clipboard.lock().unwrap() = String::from_utf8(text).unwrap();
        }
    });
    held
}
/// Copying does not wait for the window, so give it a moment.
fn holds(held: &Mutex<String>, text: &str) {
    for _ in 0..200 { if *held.lock().unwrap() == text { return; } thread::sleep(std::time::Duration::from_millis(5)); }
    assert_eq!(*held.lock().unwrap(), text);
}

#[test]
fn the_game_copies_and_pastes() {
    let mut game = setup().start();
    let held = desktop(&game, "Grüße 😀");
    game.say("paste");
    assert_eq!(game.seen(), ["pasted \"Grüße 😀\""]);
    game.say("copy ABC 世界");
    holds(&held, "ABC 世界");
    game.say("paste");
    assert_eq!(game.seen(), ["pasted \"ABC 世界\""]);
    // The most that fits, and one more.
    game.say("copy-long 16384");
    holds(&held, &"é".repeat(16384));
    game.say("copy-long 16385");
    game.say("paste");
    assert_eq!(game.seen(), [format!("pasted {:?}", "é".repeat(16384))]);
    assert!(game.errors().contains("too long for the clipboard"));
    game.end();
}

#[test]
fn a_field_copies_and_pastes() {
    let mut game = setup().start();
    let held = desktop(&game, "one\ntwo\tthree\u{7}");
    game.say("field 0 0 0 >");
    game.press(PASTE, 'v');
    game.frame();
    assert_eq!(game.seen(), ["field \">one two three\"", "cursor 14 0", "keyboard 1"]);
    game.press(COPY, 'c');
    game.frame();
    holds(&held, ">one two three");
    game.say("field-text cut");
    game.press(CUT, 'x');
    game.frame();
    holds(&held, "cut");
    assert_eq!(game.seen(), ["field \"\"", "cursor 0 0"]);
    game.say("field 1 1 6 pw");
    *held.lock().unwrap() = "a\nbcdef".into();
    game.press(PASTE, 'v');
    game.press(CUT, 'x'); // A password stays.
    game.press(COPY, 'c');
    game.frame();
    assert_eq!(game.seen(), ["field \"pwa\\nbc\"", "cursor 6 0"]);
    game.say("paste");
    assert_eq!(game.seen(), ["pasted \"a\\nbcdef\""]);
    game.end();
}

#[test]
fn without_an_answer_there_is_no_text() {
    let mut game = setup().start();
    game.say("paste"); // Nobody answers.
    game.say("copy lost"); // The question still waits, so this is given up.
    game.say("paste");
    assert_eq!(game.seen(), ["pasted \"\"", "pasted \"\""]);
    game.end();
    let mut game = Setup::new().start(); // There is not even a pipe.
    game.say("copy lost");
    game.say("paste");
    assert_eq!(game.seen(), ["pasted \"\""]);
    game.end();
}
