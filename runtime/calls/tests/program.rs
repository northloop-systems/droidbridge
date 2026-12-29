//! The program for ARM64, as one for this computer.
fn main() {
    // SAFETY: The test starts this with the shared file.
    std::process::exit(unsafe { ddb_calls_guest::ddb_fixture_main(0, std::ptr::null_mut(), std::ptr::null_mut()) });
}
