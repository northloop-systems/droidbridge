use super::*;
use std::io::{Cursor, Write};

fn view(data: &[u8], compressed: u64, content: &[u8]) -> io::Result<DeflateView<Cursor<Vec<u8>>>> {
    DeflateView::verified(Cursor::new(data.to_vec()), 0, compressed, content.len() as u64, crc32fast::hash(content))
}
fn deflate(content: &[u8]) -> Vec<u8> {
    let mut out = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(content).unwrap();
    out.finish().unwrap()
}
fn complaint<T>(result: io::Result<T>) -> String { result.err().unwrap().to_string() }

#[test]
fn the_stream_ends_exactly_where_it_should() {
    let content = b"content ".repeat(1000);
    let data = deflate(&content);
    let end = data.len() as u64;
    assert_eq!(view(&data, end, &content).unwrap().read(&mut []).unwrap(), 0);
    assert!(complaint(view(&data, end + 9, &content)).contains("does not match"));
    assert!(complaint(view(&data[..data.len() / 2], end, &content)).contains("extent is truncated"));
    assert!(complaint(view(&data, end / 2, &content)).contains("truncated or invalid"));
    assert!(complaint(view(&data, end, &content[1..])).contains("exceeds its declared"));
    assert!(complaint(view(b"\xff\xff", 2, &content)).contains("invalid raw Deflate"));
    assert!(complaint(DeflateView::verified(Cursor::new(data), u64::MAX, 2, 1, 0)).contains("overflow"));
}

#[test]
fn endless_jumping_and_changed_files_are_errors() {
    let content: Vec<u8> = (0..30u32 << 20).map(|i| (i >> 12) as u8).collect();
    let data = deflate(&content);
    let mut jumping = view(&data, data.len() as u64, &content).unwrap();
    let jumps = (0..1000).map(|i| { jumping.seek(SeekFrom::Start([0, 10, 20][i % 3] << 20)).unwrap(); jumping.read(&mut [0]) }).take_while(|r| r.is_ok()).count();
    assert!((40..200).contains(&jumps) && complaint(jumping.read(&mut [0])).contains("budget"), "{jumps}");
    let mut changed = view(&data, data.len() as u64, &content).unwrap();
    changed.reader = Cursor::new(deflate(b"short"));
    assert!(complaint(changed.read(&mut [0])).contains("finished early"));
}
