#![cfg(feature = "nested-apk-stream")]

use droidbridge::nested_apk::NestedApk;
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "ddb-nested-apk-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("test scratch: {err}"),
            }
        }
    }

    fn bundle(&self, method: CompressionMethod, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join("authored.apkm");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        zip.start_file(name, SimpleFileOptions::default().compression_method(method)).unwrap();
        zip.write_all(bytes).unwrap();
        zip.finish().unwrap();
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bytes(count: usize) -> Vec<u8> {
    let mut seed = 97u32;
    (0..count).map(|i| {
        // Deterministic asset-like mixtures, both dictionary matches and literals.
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        if i / 733 % 4 == 0 { (i % 41) as u8 } else { (seed >> 8) as u8 }
    }).collect()
}

#[test]
fn verified_deflate_restarts_match_original_at_nonsequential_boundaries() {
    let fixture = Fixture::new();
    let expanded = bytes(17 * 1024 * 1024 + 23);
    let name = "nested/split_fixture.apk";
    let path = fixture.bundle(CompressionMethod::Deflated, name, &expanded);
    let mut view = NestedApk::open(&path, name).unwrap();
    assert_eq!(view.len(), expanded.len() as u64);
    assert!(view.compressed_len() < view.len());
    assert!(view.budget().checkpoints >= 4);
    let mut actual = [0; 7001];
    for start in [16_000_313, 4_194_283, 8_000_123, 0, 10_232_127, 6_421_234, 16_012_311] {
        assert_eq!(view.seek(SeekFrom::Start(start)).unwrap(), start);
        view.read_exact(&mut actual).unwrap();
        assert_eq!(actual, expanded[start as usize..start as usize + actual.len()]);
    }
    let mut sequential = NestedApk::open(&path, name).unwrap();
    let mut offset = 0;
    while offset < expanded.len() {
        let n = sequential.read(&mut actual).unwrap();
        assert!(n > 0);
        assert_eq!(&actual[..n], &expanded[offset..offset + n]);
        offset += n;
    }
    assert_eq!(sequential.budget().replayed_bytes, expanded.len() as u64);
    view.seek(SeekFrom::End(-19)).unwrap();
    let mut tail = Vec::new();
    view.read_to_end(&mut tail).unwrap();
    assert_eq!(tail, expanded[expanded.len() - 19..]);
    assert_eq!(view.budget().expanded_disk_bytes, 0);
    assert!(view.budget().retained_payload_bytes < 9 * 1024 * 1024);
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
}

#[test]
fn stored_view_uses_exact_verified_archive_range_and_retains_no_payload() {
    let fixture = Fixture::new();
    let expanded = bytes(173_108);
    let path = fixture.bundle(CompressionMethod::Stored, "P.APK", &expanded);
    assert!(NestedApk::open(&path, "p.apk").is_err());
    assert!(NestedApk::open(&path, "../P.APK").is_err());
    let mut view = NestedApk::open(&path, "P.APK").unwrap();
    assert_eq!(view.compressed_len(), view.len());
    assert_eq!(view.budget().retained_payload_bytes, 0);
    assert_eq!(view.seek(SeekFrom::Start(u64::MAX)).unwrap(), u64::MAX);
    assert!(view.seek(SeekFrom::Current(1)).is_err());
    assert_eq!(view.read(&mut [0; 1]).unwrap(), 0);
    assert!(view.seek(SeekFrom::End(-200_000)).is_err());
    view.seek(SeekFrom::Start(99)).unwrap();
    view.seek(SeekFrom::Current(99)).unwrap();
    let mut actual = Vec::new();
    view.read_to_end(&mut actual).unwrap();
    assert_eq!(actual, expanded[198..]);
}

fn central(bytes: &[u8]) -> usize {
    let e = bytes.len() - 22;
    assert_eq!(&bytes[e..e + 4], b"PK\x05\x06");
    let c = u32::from_le_bytes(bytes[e + 16..e + 20].try_into().unwrap()) as usize;
    assert_eq!(&bytes[c..c + 4], b"PK\x01\x02");
    c
}

#[test]
fn rejects_consistent_zip_envelope_with_wrong_crc_or_extent_before_serving() {
    let fixture = Fixture::new();
    let expanded = bytes(137_209);
    for method in [CompressionMethod::Deflated, CompressionMethod::Stored] {
        let path = fixture.bundle(method, "one.apk", &expanded);
        let original = fs::read(&path).unwrap();
        let c = central(&original);
        let mut crc = original.clone();
        crc[14] ^= 1;
        crc[c + 16] ^= 1;
        fs::write(&path, crc).unwrap();
        let Err(err) = NestedApk::open(&path, "one.apk") else { panic!("wrong CRC admitted") };
        assert!(err.to_string().contains("CRC"), "{err}");
        if method == CompressionMethod::Deflated {
            let mut size = original;
            let wrong = ((expanded.len() - 1) as u32).to_le_bytes();
            size[22..26].copy_from_slice(&wrong);
            size[c + 24..c + 28].copy_from_slice(&wrong);
            fs::write(&path, size).unwrap();
            let Err(err) = NestedApk::open(&path, "one.apk") else { panic!("wrong size admitted") };
            assert!(err.to_string().contains("extent"), "{err}");
        }
    }
}
