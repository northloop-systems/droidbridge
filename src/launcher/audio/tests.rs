use super::*;

#[test]
fn blocks_are_checked() {
    let make = |rate: u32, channels: u32, size: u32, have: usize| { let mut v: Vec<u8> = [rate, channels, size].iter().flat_map(|n| n.to_le_bytes()).collect(); v.resize(12 + have, 0); v };
    assert_eq!(block(&make(24000, 2, 8, 8)).unwrap(), Some((24000, 2, 8)));
    assert_eq!(block(&make(24000, 2, 8, 7)).unwrap(), None);
    for (rate, channels, size) in [(0, 2, 8), (24000, 0, 8), (24000, 9, 18), (24000, 2, 6), (24000, 2, 0), (24000, 1, 1 << 17)] { assert!(block(&make(rate, channels, size, 0)).is_err()); }
}

#[test]
fn volume_is_squared() {
    let mut data = 1000i16.to_le_bytes().to_vec();
    data.extend((-1000i16).to_le_bytes());
    scale(&mut data, 50);
    assert_eq!(data, [250i16.to_le_bytes(), (-250i16).to_le_bytes()].concat());
}

#[test]
fn a_broken_stream_of_sound_is_an_error() {
    let good: Vec<u8> = [8000u32, 1, 4].iter().flat_map(|n| n.to_le_bytes()).chain([1, 2, 3, 4]).collect();
    let mut random = common::Random(4);
    for _ in 0..50_000 {
        let bad = random.damage(&good);
        if let Ok(Some((rate, channels, size))) = block(&bad) { assert!(bad.len() >= 12 + size); length(rate, channels, size); }
    }
}
