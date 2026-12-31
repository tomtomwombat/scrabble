use std::error::Error;
use std::fmt;

/// A word placement and the tiles used to make it. A `?` in `tiles` means
/// that the corresponding letter in `word` was played using a blank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word<S: AsRef<str> = String> {
    word: S,
    tiles: S,
    vertical: bool,
    row: usize,
    col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordError {
    InvalidSpelling,
    InvalidTiles,
}

impl fmt::Display for WordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpelling => {
                f.write_str("word must contain 1 to 31 lowercase ASCII letters")
            }
            Self::InvalidTiles => f.write_str("tiles must match the word, using ? for each blank"),
        }
    }
}

impl Error for WordError {}

impl<S: AsRef<str>> Word<S> {
    pub fn new(
        word: S,
        tiles: S,
        vertical: bool,
        row: usize,
        col: usize,
    ) -> Result<Self, WordError> {
        let spelling = word.as_ref().as_bytes();
        let tile_bytes = tiles.as_ref().as_bytes();
        if spelling.is_empty()
            || spelling.len() > 31
            || !spelling.iter().all(u8::is_ascii_lowercase)
        {
            return Err(WordError::InvalidSpelling);
        }
        if tile_bytes.len() != spelling.len()
            || !tile_bytes
                .iter()
                .zip(spelling)
                .all(|(&tile, &letter)| tile == letter || tile == b'?')
        {
            return Err(WordError::InvalidTiles);
        }
        Ok(Self {
            word,
            tiles,
            vertical,
            row,
            col,
        })
    }

    pub fn len(&self) -> usize {
        self.word.as_ref().len()
    }

    pub fn word(&self) -> &str {
        self.word.as_ref()
    }

    pub fn tiles(&self) -> &str {
        self.tiles.as_ref()
    }

    pub fn into_owned(self) -> Word<String> {
        Word {
            word: self.word.as_ref().to_owned(),
            tiles: self.tiles.as_ref().to_owned(),
            vertical: self.vertical,
            row: self.row,
            col: self.col,
        }
    }

    pub fn vertical(&self) -> bool {
        self.vertical
    }

    pub fn row(&self) -> usize {
        self.row
    }

    pub fn col(&self) -> usize {
        self.col
    }

    /// Coordinate `(column, row)` of the ith letter.
    pub fn coord(&self, index: usize) -> (usize, usize) {
        if self.vertical {
            (self.col, self.row + index)
        } else {
            (self.col + index, self.row)
        }
    }
}
