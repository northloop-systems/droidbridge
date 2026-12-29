use super::*;
use common::{class, dex, Random, NATIVE, STATIC};

#[test]
fn relinks_only_system_loads() {
    let before = class("java/lang/System");
    let (after, loads) = relink(&before).unwrap().unwrap();
    assert!(loads);
    assert_eq!(after[8..10], [0, 13]);
    assert!(after.ends_with(b"\x01\0\x16ddb/runtime/NativeLoad\x07\0\x09\x01\0\x18ddb/runtime/SharedMemory\x07\0\x0bBODY"));
    assert!(after.windows(5).any(|w| w == [10, 0, 10, 0, 7]));
    assert!(relink(&class("com/example/Other")).unwrap().is_none());
    assert!(relink(&class("java/lang/Runtime")).is_err());
    for end in 0..before.len() - 4 { assert!(relink(&before[..end]).is_err()); }
}

#[test]
fn picks_the_needed_parts() {
    for name in ["base.apk", "com.example.game.apk", "split_config.arm64_v8a.apk", "config.arm64_v8a.apk", "split_UnityDataAssetPack.apk"] { assert!(needed(name), "{name}"); }
    for name in ["config.en.apk", "split_config.xxhdpi.apk", "split_config.x86_64.apk", "icon.png", "split_extra.config.de.apk"] { assert!(!needed(name), "{name}"); }
}

#[test]
fn damaged_dex_is_an_error() {
    let mut dex = vec![0xff; 200];
    dex[..8].copy_from_slice(b"dex\n035\0");
    dex[32..36].copy_from_slice(&200u32.to_le_bytes());
    dex[40..44].copy_from_slice(&0x12345678u32.to_le_bytes());
    assert!(Dex(&dex).read(&mut BTreeSet::new(), &mut Vec::new()).is_err());
}

#[test]
fn damaged_code_is_an_error() {
    let good = dex(&[("a/B", &[("one", "()V", NATIVE), ("two", "(Ljava/lang/String;[[I)Z", STATIC), ("three", "()V", 1)]), ("a/C", &[])]);
    let read = |data: &[u8]| { let (mut classes, mut natives) = (BTreeSet::new(), Vec::new()); Dex(data).read(&mut classes, &mut natives).map(|()| (classes.len(), natives)) };
    let (classes, natives) = read(&good).unwrap();
    assert_eq!((classes, natives), (2, vec![("a/B".into(), "one".into(), "()V".into(), 'I'), ("a/B".into(), "two".into(), "(Ljava/lang/String;[[I)Z".into(), 'S')]));
    let class = class("java/lang/System");
    let mut random = Random(3);
    for _ in 0..50_000 {
        let mut bad = random.damage(&good);
        // The size is checked first, so correct it to get further.
        if bad.len() > 36 { let size = bad.len() as u32; bad[32..36].copy_from_slice(&size.to_le_bytes()); }
        let _ = read(&bad);
        let _ = relink(&random.damage(&class));
    }
    let mut long = good.clone();
    // A number that does not end.
    let data = u32::from_le_bytes(good[100..104].try_into().unwrap()) as usize + 24;
    let at = u32::from_le_bytes(good[data..data + 4].try_into().unwrap()) as usize;
    long[at..at + 5].fill(0xff);
    assert!(read(&long).is_err());
}

#[test]
fn unity_gets_only_the_methods_it_needs() {
    let has = |owner: &str, name: &str, signature: &str| connected(&(format!("com/unity3d/player/{owner}"), name.into(), signature.into(), 'I'), true);
    assert!(has("Camera2Wrapper", "initCamera2Jni", "()V") && has("HFPStatus", "deinitHFPStatusJni", "()V") && has("OrientationLockListener", "nativeUpdateOrientationLockState", "(I)V"));
    assert!(!has("Camera2Wrapper", "other", "()V") && !has("UnityPlayer", "nativeRender", "()V") && !has("Unknown", "load", "()V"));
    assert!(!connected(&("other/NativeLoader".into(), "load".into(), "(Ljava/lang/String;)Z".into(), 'S'), true));
}

#[test]
fn the_best_screen_is_picked() {
    let pick = |names: &[&str]| density(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
    assert_eq!(pick(&["split_config.mdpi.apk", "a/split_config.xhdpi.apk", "base.apk"]).as_deref(), Some("a/split_config.xhdpi.apk"));
    assert_eq!(pick(&["base.apk", "config.en.apk"]), None);
}

#[test]
fn damaged_app_files_are_errors() {
    let folder = tempfile::tempdir().unwrap();
    let read = |text: &str| { fs::write(folder.path().join("app"), text).unwrap(); App::read(folder.path()) };
    let good = "package=a.b\nversion_code=1\nversion=1.0\nsigner=aa\noriginal_signer=bb\nsplit=x.apk\n";
    assert_eq!(read(good).unwrap().text(), good);
    for line in ["package=a.b\n", "version_code=1\n", "version=1.0\n", "signer=aa\n"] { assert!(read(&good.replacen(line, "", 1)).is_err(), "{line}"); }
    assert!(read(&good.replace("code=1", "code=x")).is_err());
}
