use droidbridge::packaged_assets::AssetArchive;
use std::io::{Cursor, ErrorKind, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

fn apk(files: &[(&str, &[u8], CompressionMethod)], dirs: &[&str]) -> AssetArchive<Cursor<Vec<u8>>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, method) in files {
        zip.start_file(*name, SimpleFileOptions::default().compression_method(*method)).unwrap();
        zip.write_all(bytes).unwrap();
    }
    for dir in dirs {
        zip.add_directory(*dir, SimpleFileOptions::default()).unwrap();
    }
    let src = zip.finish().unwrap();
    let len = src.get_ref().len() as u64;
    AssetArchive::from_verified_view(src, len).unwrap()
}

const S: CompressionMethod = CompressionMethod::Stored;
const D: CompressionMethod = CompressionMethod::Deflated;

#[test]
fn shared_package_exact_paths_lists_and_independent_offset_streams() {
    let set = apk(&[
        ("AndroidManifest.xml", b"container-only test", S),
        ("assets/fixture/third", b"0123456789", S),
        ("assets/fixture/first", b"deflated bytes", D),
        ("assets/root", b"", S),
        ("assets/fixture/second", b"split content", D),
        ("assets/own/data", b"one more", S),
    ], &["assets/explicit/"]);
    assert_eq!(set.file_count(), 5);
    assert_eq!(set.list("").unwrap(), ["explicit", "fixture", "own", "root"]);
    assert_eq!(set.list("fixture").unwrap(), ["first", "second", "third"]);
    assert_eq!(set.list("own").unwrap(), ["data"]);
    assert!(set.list("explicit").unwrap().is_empty());
    assert_eq!(set.list("missing").unwrap_err().kind(), ErrorKind::NotFound);
    let mut first = set.open("fixture/first").unwrap();
    let mut second = set.open("fixture/second").unwrap();
    let mut third = set.open("fixture/third").unwrap();
    let mut actual = [0; 32];
    let n = first.read_at(9, &mut actual).unwrap();
    assert_eq!(&actual[..n], b"bytes");
    let n = third.read_at(3, &mut actual[..5]).unwrap();
    assert_eq!(&actual[..n], b"34567");
    let n = second.read_at(6, &mut actual).unwrap();
    assert_eq!(&actual[..n], b"content");
    let n = first.read_at(0, &mut actual[..8]).unwrap();
    assert_eq!(&actual[..n], b"deflated");
    assert_eq!(third.read_at(third.len(), &mut actual).unwrap(), 0);
    assert!(third.read_at(third.len() + 1, &mut actual).is_err());
    assert!(third.read_at(0, &mut vec![0; 128 * 1024 + 1]).is_err());
    assert!(set.open("root").unwrap().is_empty());
    assert!(set.open("ABSENT").is_err());
    assert!(set.open("AndroidManifest.xml").is_err());
    for invalid in ["../fixture/first", "/fixture/first", "fixture//first", "fixture\\first", "fixture/./third", "a:b"] {
        let Err(error) = set.open(invalid) else { panic!("unsafe path admitted: {invalid:?}"); };
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }
}
