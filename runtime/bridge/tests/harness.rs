//! The game's side of the bridge as a program for this computer, for tests/guest.
fn main() { std::process::exit(ddb_guest::ddb_fixture_main(0, std::ptr::null_mut(), std::ptr::null_mut())) }
