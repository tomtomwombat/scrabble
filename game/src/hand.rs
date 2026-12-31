use std::fmt;
use std::ops::{Index, IndexMut};

use crate::tile;

/// Tile counts indexed by letter (`a` is 0, `z` is 25, blank is 26).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hand([u8; 27]);

impl Hand {
    pub fn iter(&self) -> impl Iterator<Item = &'_ u8> {
        self.0.iter()
    }

    pub fn len(&self) -> usize {
        self.0.iter().map(|&count| count as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn add(&mut self, letter: u8) {
        let count = &mut self[tile::index(letter)];
        *count = count.checked_add(1).expect("hand count overflow");
    }

    pub fn blank_count(&self) -> u8 {
        self[26usize]
    }

    pub fn remove(&mut self, letter: u8) -> bool {
        let count = &mut self[tile::index(letter)];
        if *count == 0 {
            false
        } else {
            *count -= 1;
            true
        }
    }

    pub fn contains(&self, other: &Hand) -> bool {
        (0..27usize).all(|i| self[i] <= other[i])
    }
}

impl From<&str> for Hand {
    fn from(letters: &str) -> Self {
        let mut hand = Self::default();
        for letter in letters.bytes() {
            hand.add(letter);
        }
        hand
    }
}

impl Index<usize> for Hand {
    type Output = u8;
    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}

impl IndexMut<usize> for Hand {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}

impl fmt::Display for Hand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for i in 0..=26usize {
            for _ in 0..self[i] {
                write!(f, "{}", tile::byte(i) as char)?;
            }
        }
        Ok(())
    }
}
