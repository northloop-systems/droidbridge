use ddb_managed_fixture::admitted_activity;

#[test]
fn supports_alternate_identity() {
    let input = "package: name='dev.ddb.alternate' versionCode='1'\nlaunchable-activity: name='dev.ddb.alternate.AlternateActivity' label=''\n";
    assert_eq!(admitted_activity(input).unwrap(), ("dev.ddb.alternate", "dev.ddb.alternate.AlternateActivity"));
}

#[test]
fn rejects_malformed_ambiguous_and_unbound_identity() {
    for input in [
        "package: name='example.ok'\nlaunchable-activity: name='example.other.Splash'\n",
        "package: name='example.ok'\nlaunchable-activity: name='example.okay.Splash'\n",
        "package: name='example.ok'\nlaunchable-activity: name='example.ok.Activity'\nlaunchable-activity: name='example.ok.Other'\n",
        "package: name='example.ok'\npackage: name='example.other'\nlaunchable-activity: name='example.ok.Activity'\n",
        "package: name='example.ok'\nlaunchable-activity: name='example.ok/../Bad'\n",
    ] {
        assert!(admitted_activity(input).is_err(), "{input:?}");
    }
}
