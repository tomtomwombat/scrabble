pub const BLANK: u8 = b'?';

pub const STANDARD_LETTER_SCORES: [u8; 27] = [
    1, 3, 3, 2, 1, 4, 2, 4, 1, 8, 5, 1, 3, 1, 1, 3, 10, 1, 1, 1, 1, 4, 4, 8, 4, 10, 0,
];
pub const STANDARD_TILE_COUNTS: [u8; 27] = [
    9, 2, 2, 4, 12, 2, 3, 2, 9, 1, 1, 4, 2, 6, 8, 2, 1, 6, 4, 6, 4, 2, 2, 1, 2, 1, 2,
];

pub fn index(tile: u8) -> usize {
    match tile {
        b'a'..=b'z' => (tile - b'a') as usize,
        BLANK => 26,
        _ => panic!("tile must be lowercase a-z or '?' for a blank"),
    }
}

pub fn byte(i: usize) -> u8 {
    match i {
        0..=25 => i as u8 + b'a',
        26 => BLANK,
        _ => panic!("tile must be in 0..=26"),
    }
}

pub fn score(tile: u8, scoring: &[u8; 27]) -> u32 {
    scoring[index(tile)] as u32
}
