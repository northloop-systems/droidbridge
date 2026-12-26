use ddb_managed_fixture::{fixture_activity, palette, render, ACTIVITY};

#[test]
fn accepts_one_exact_authored_component_not_arbitrary_activity() {
    let report = concat!(
        "package: name='org.northloop.ddb.fixture' versionCode='1'\n",
        "launchable-activity: name='org.northloop.ddb.fixture.BootActivity' label='Probe'\n",
    );
    assert_eq!(fixture_activity(report).unwrap(), ACTIVITY);
    assert!(fixture_activity(&report.replace("BootActivity", "OtherActivity")).is_err());
    assert!(fixture_activity(&format!("{report}{report}")).is_err());
}

#[test]
fn fixture_palette_is_read_through_the_memory_asset_catalog() {
    assert_eq!(palette(b"d04020").unwrap(), "d04020");
    assert!(palette(b"d04020\n").is_err());
    assert!(palette(b"zzzzzz").is_err());
}

#[test]
fn creates_exact_pixels_from_a_complete_opaque_frame() {
    let frame = render("DDB_FRAME 1 32 24\nCLEAR 112233\nRECT 6 5 20 17 d04020\nEND\n").unwrap();
    let payload = frame.strip_prefix(b"P6\n32 24\n255\n").unwrap();
    let address = |x: usize, y: usize| (y * 32 + x) * 3;
    assert_eq!(payload.len(), 32 * 24 * 3);
    assert_eq!(&payload[..3], [17, 34, 51]);
    assert_eq!(&payload[address(6, 5)..address(6, 5)+3], [208, 64, 32]);
    assert_eq!(&payload[address(20, 5)..address(20, 5)+3], [17, 34, 51]);
}

#[test]
fn incomplete_and_noncanvas_commands_emit_no_frame() {
    assert!(render("DDB_FRAME 1 32 24\nCLEAR 112233\n").is_err());
    assert!(render("DDB_FRAME 1 32 24\nCLEAR 112233\nRECT 0 0 40 17 d04020\nEND\n").is_err());
    assert!(render("DDB_FRAME 1 32 24\nCLEAR 112233\nEND\nCLEAR 000000\n").is_err());
}

#[test]
fn internal_profile_helper_requires_a_standalone_apk_extension() {
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_ddb-managed-fixture"))
        .args(["profile", "unused.apkm", "unused.txt"]).output().unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8(result.stderr).unwrap().contains("single .apk file"));
}
