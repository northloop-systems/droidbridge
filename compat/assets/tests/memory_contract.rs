use ddb_assets::{AccessMode, AssetCatalog, AssetEntry, Error, Origin};

const ASSETS: &[AssetEntry<'_>] = &[
    AssetEntry { name: "fixtures/empty.bin", bytes: b"" },
    AssetEntry { name: "fixtures/payload.bin", bytes: b"ABCD" },
];

#[test]
fn opened_assets_have_independent_cursors_and_clamp_reads_at_eof() {
    let assets = AssetCatalog::new(ASSETS).unwrap();
    let mut a = assets.open("fixtures/payload.bin", AccessMode::Streaming).unwrap();
    let mut b = assets.open("fixtures/payload.bin", AccessMode::Random).unwrap();
    assert_eq!(a.mode(), AccessMode::Streaming);
    assert_eq!(a.length(), 4);
    let mut two = [0; 2];
    assert_eq!(a.read(&mut two), 2);
    assert_eq!(&two, b"AB");
    assert_eq!(b.position(), 0);
    let mut other = [0; 6];
    assert_eq!(b.read(&mut other), 4);
    assert_eq!(&other[..4], b"ABCD");
    assert_eq!(b.read(&mut other), 0);
    assert_eq!(a.remaining(), 2);
    assert_eq!(a.buffer(), b"ABCD");
}

#[test]
fn seek_semantics_match_offset_origin_and_preserve_cursor_on_failure() {
    let assets = AssetCatalog::new(ASSETS).unwrap();
    let mut item = assets.open("fixtures/payload.bin", AccessMode::Buffer).unwrap();
    assert_eq!(item.seek(-1, Origin::End), Ok(3));
    assert_eq!(item.seek(-2, Origin::Current), Ok(1));
    assert_eq!(item.seek(4, Origin::Start), Ok(4));
    assert_eq!(item.seek(1, Origin::Current), Err(Error::SeekOutOfRange));
    assert_eq!(item.seek(-5, Origin::End), Err(Error::SeekOutOfRange));
    assert_eq!(item.seek(i64::MAX, Origin::Current), Err(Error::SeekOutOfRange));
    assert_eq!(item.position(), 4);
}

#[test]
fn empty_assets_and_exact_names_are_supported_without_host_lookup() {
    let assets = AssetCatalog::new(ASSETS).unwrap();
    let mut empty = assets.open("fixtures/empty.bin", AccessMode::Unknown).unwrap();
    assert_eq!(empty.length(), 0);
    assert_eq!(empty.read(&mut [0; 1]), 0);
    assert_eq!(empty.seek(0, Origin::End), Ok(0));
    for name in ["payload.bin", "fixtures/PAYLOAD.BIN", "missing"] {
        assert_eq!(assets.open(name, AccessMode::Unknown).err(), Some(Error::NotFound));
    }
}

#[test]
fn only_explicit_sorted_names_enter_the_catalog() {
    let entries = [
        AssetEntry { name: "z", bytes: b"1" },
        AssetEntry { name: "a", bytes: b"2" },
    ];
    assert_eq!(AssetCatalog::new(&entries).err(), Some(Error::InvalidCatalog));
    let entries = [
        AssetEntry { name: "same", bytes: b"1" },
        AssetEntry { name: "same", bytes: b"2" },
    ];
    assert_eq!(AssetCatalog::new(&entries).err(), Some(Error::InvalidCatalog));
}

#[test]
fn android_mode_and_seek_constants_are_mapped_explicitly() {
    assert_eq!(AccessMode::try_from(0), Ok(AccessMode::Unknown));
    assert_eq!(AccessMode::try_from(1), Ok(AccessMode::Random));
    assert_eq!(AccessMode::try_from(2), Ok(AccessMode::Streaming));
    assert_eq!(AccessMode::try_from(3), Ok(AccessMode::Buffer));
    assert_eq!(AccessMode::try_from(4), Err(Error::InvalidAccessMode));
    assert_eq!(Origin::try_from(0), Ok(Origin::Start));
    assert_eq!(Origin::try_from(1), Ok(Origin::Current));
    assert_eq!(Origin::try_from(2), Ok(Origin::End));
    assert_eq!(Origin::try_from(-1), Err(Error::InvalidSeekOrigin));
}
