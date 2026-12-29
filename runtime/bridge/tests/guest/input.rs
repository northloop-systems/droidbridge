//! The mouse, the keyboard and text fields.
use crate::session::{Session, Setup};

const DOWN: u32 = 16;
const UP: u32 = 17;
const CTRL: u32 = 0x1000 << 16;
impl Session {
    pub fn key(&mut self, action: u32, code: u32, character: char) { self.say(&format!("event {action} {code} {}", character as u32)); }
    pub fn press(&mut self, code: u32, character: char) { self.key(DOWN, code, character); self.key(UP, code, character); }
}

#[test]
fn the_mouse_moves_and_clicks() {
    let mut game = Setup::new().start();
    // Only the last of several moves counts, but none is lost before a click.
    for event in ["7 1 1", "7 2 2", "7 30.5 40", "0 31 41", "2 32 42", "2 33 43", "1 33 43", "7 5 5"] { game.say(&format!("point {event}")); }
    game.frame();
    let pointer = |action, x, y, held| format!("pointer {action} at {x} {y} buttons {held} pressure {held} wheel 0 source 0x2002 tool 3");
    assert_eq!(game.seen(), [pointer(7, "30.5", "40", 0), pointer(0, "31", "41", 1), pointer(2, "33", "43", 1), pointer(1, "33", "43", 0), pointer(7, "5", "5", 0)]);
    // Steps of the wheel add up, at the place of the pointer.
    for event in ["8 0 1", "8 0 1.5", "8 0 -0.5"] { game.say(&format!("point {event}")); }
    game.frame();
    assert_eq!(game.seen(), ["pointer 8 at 5 5 buttons 0 pressure 0 wheel 2 source 0x2002 tool 3"]);
    // Nothing comes of steps that cancel out, unknown actions, or places that are none.
    for event in ["8 0 1", "8 0 -1", "5 1 1", "0 nan 1", "0 1 inf"] { game.say(&format!("point {event}")); }
    game.frame();
    assert!(game.seen().is_empty());
    game.end();
}

#[test]
fn keys_are_held_and_repeat() {
    let mut game = Setup::new().start();
    game.key(DOWN, 29, 'a');
    game.key(DOWN, 29, 'a');
    game.key(DOWN, 29 | CTRL, 'a');
    game.key(UP, 29, 'a');
    game.key(UP, 29, 'a'); // It is up already.
    game.press(500, 'x'); // There is no such key.
    game.press(0, 'x');
    game.press(54, 'y'); // On another layout.
    game.frame();
    let key = |what, code, meta, letter: char, repeat| format!("key {what} {code} meta {meta:#x} char {} layout {} repeat {repeat} source 0x101 device -1", letter as u32, letter as u32);
    assert_eq!(game.seen(), [key("down", 29, 0, 'a', 0), key("down", 29, 0, 'a', 1), key("down", 29, 0x1000, 'a', 2), key("up", 29, 0, 'a', 0), key("down", 54, 0, 'y', 0), key("up", 54, 0, 'y', 0)]);
    game.end();
}

#[test]
fn a_flood_of_input_arrives_in_order() {
    let mut game = Setup::new().start();
    for i in 0..100 { game.press(29 + i % 26, 'a'); }
    for _ in 0..3 { game.frame(); }
    let seen = game.seen();
    assert_eq!(seen.len(), 200);
    for (i, pair) in seen.chunks(2).enumerate() { assert!(pair[0].starts_with(&format!("key down {} ", 29 + i % 26)) && pair[1].starts_with("key up "), "{pair:?}"); }
    game.end();
}

#[test]
fn typing_goes_to_the_open_field() {
    let mut game = Setup::new().start();
    game.say("field 0 0 0 Hé😀");
    game.frame();
    assert_eq!(game.seen(), ["field \"Hé😀\"", "cursor 4 0", "keyboard 1"]);
    game.press(29, 'b');
    game.press(67, '\0'); // Backspace
    game.press(67, '\0'); // This takes the whole emoji.
    game.press(30, '世');
    game.press(59, '\0'); // Shift types nothing.
    game.frame();
    assert_eq!(game.seen(), ["field \"Hé世\"", "cursor 3 0"]);
    game.frame();
    assert!(game.seen().is_empty());
    game.say("field-text other");
    game.press(29, '!');
    game.frame();
    assert_eq!(game.seen(), ["field \"other!\"", "cursor 6 0"]);
    // Enter submits, two frames later.
    game.press(66, '\n');
    let mut seen = Vec::new();
    for _ in 0..4 { game.frame(); seen.push(game.seen()); }
    assert_eq!(seen, [&["field \"other!\"", "cursor 6 0"][..], &[], &["field \"other!\"", "cursor 6 0", "field closed", "keyboard 0"], &[]]);
    game.press(29, 'a');
    game.frame();
    assert_eq!(game.seen().len(), 2, "keys go to the game again");
    game.end();
}

#[test]
fn fields_can_be_long_or_have_a_limit() {
    let mut game = Setup::new().start();
    game.say("field 0 0 3 ab");
    for letter in ['c', 'd'] { game.press(29, letter); }
    game.frame();
    assert_eq!(game.seen(), ["field \"abc\"", "cursor 3 0", "keyboard 1"]);
    game.press(67, '\0');
    game.press(29, '😀'); // This would be one too many.
    game.say("field-limit"); // The game's own calls about looks change nothing.
    game.frame();
    assert_eq!(game.seen(), ["field \"ab\"", "cursor 2 0"]);
    game.say("field-hide");
    game.frame();
    assert_eq!(game.seen(), ["keyboard 0"]);
    game.say("field 1 0 0 two");
    game.press(66, '\n');
    game.press(29, 'x');
    game.frame();
    assert_eq!(game.seen(), ["field \"two\\nx\"", "cursor 5 0", "keyboard 1"]);
    game.press(111, '\0'); // Escape
    game.frame();
    assert_eq!(game.seen(), ["field canceled", "field closed", "keyboard 0"]);
    game.end();
}

#[test]
fn a_held_key_does_not_type_into_a_new_field() {
    let mut game = Setup::new().start();
    game.key(DOWN, 48, 't');
    game.frame();
    assert_eq!(game.seen().len(), 1);
    game.say("field 0 0 0 ");
    game.key(DOWN, 48, 't');
    game.key(UP, 48, 't');
    game.press(48, 't');
    game.frame();
    let seen = game.seen();
    assert!(seen[0].contains("repeat 1") && seen[1].starts_with("key up 48"), "{seen:?}");
    assert_eq!(seen[2..], ["field \"t\"", "cursor 1 0", "keyboard 1"]);
    game.end();
}
