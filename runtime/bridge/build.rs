//! Builds the pretend game for tests/guest as a library that can be loaded.
use std::{env, path::Path, process::Command};

fn main() {
    let out = env::var("OUT_DIR").expect("Cargo sets this");
    let build = |args: &[&str]| {
        let done = Command::new(env::var_os("RUSTC").expect("Cargo sets this")).args(["--edition=2021", "--out-dir", &out]).args(args).status();
        assert!(done.is_ok_and(|s| s.success()), "the pretend game does not build");
    };
    build(&["--crate-type=rlib", "--crate-name=ddb_fixture_jni", "-Cpanic=abort", "src/abi.rs"]);
    build(&["--crate-type=cdylib", "--crate-name=ddb_test_game", "-Cpanic=abort", "--extern", &format!("ddb_fixture_jni={out}/libddb_fixture_jni.rlib"), "tests/game/src/lib.rs"]);
    println!("cargo:rustc-env=PRETEND_GAME={}", Path::new(&out).join("libddb_test_game.so").display());
    for path in ["src/abi.rs", "src/general.rs", "tests/game/src"] { println!("cargo:rerun-if-changed={path}"); }
}
