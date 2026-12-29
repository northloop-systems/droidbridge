//! Damaged and hostile files must give an error, never a crash or a wrong result.
//! Each case changes a good file in a way that repeats with every run.
use common::{elf, zip, Random};
use droidbridge::{inspect, install_metadata::{asset_only_extent, InstallMetadata}, nested_apk::NestedApk, packaged_assets::AssetArchive};
use std::{fs, io::{Cursor, Read}};

fn app() -> Vec<u8> {
    zip(&[("AndroidManifest.xml", b"manifest"), ("classes.dex", b"dex"), ("lib/arm64-v8a/liba.so", &elf(183)), ("assets/folder/file.txt", &b"text ".repeat(50)), ("assets/a.png", b"picture")])
}

#[test]
fn damaged_archives_are_errors() {
    let good = app();
    let mut random = Random(1);
    let (mut refused, mut served) = (0, 0);
    for _ in 0..30_000 {
        let bad = random.damage(&good);
        let len = bad.len() as u64;
        let _ = InstallMetadata::read(Cursor::new(&bad), len);
        let _ = asset_only_extent(Cursor::new(&bad), len);
        let Ok(assets) = AssetArchive::from_verified_view(Cursor::new(&bad), len) else { refused += 1; continue };
        // What still opens has the right content, because of its checksum.
        for (name, content) in [("folder/file.txt", b"text ".repeat(50)), ("a.png", b"picture".to_vec())] {
            let Ok(mut file) = assets.open(name) else { continue };
            let mut data = vec![0; 300];
            let n = file.read_at(0, &mut data).unwrap();
            assert_eq!(data[..n], content);
            served += 1;
        }
    }
    assert!(refused > 1_000 && served > 1_000, "{refused} {served}");
}

#[test]
fn damaged_bundles_are_errors() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("app.apkm");
    let inner = app();
    let good = zip(&[("base.apk", &inner), ("other.apk", &app())]);
    let mut random = Random(2);
    let (mut refused, mut served) = (0, 0);
    for _ in 0..8_000 {
        fs::write(&path, random.damage(&good)).unwrap();
        let _ = inspect(&path);
        match NestedApk::open(&path, "base.apk") {
            Err(_) => refused += 1,
            Ok(mut apk) => { let mut data = Vec::new(); apk.read_to_end(&mut data).unwrap(); assert_eq!(data, inner); served += 1; }
        }
    }
    assert!(refused > 1_000 && served > 1_000, "{refused} {served}");
}
