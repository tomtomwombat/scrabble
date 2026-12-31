use crate::{Board, Dictionary, Hand, Strategy, Turn, TurnFuture, Word};

/// A small dictionary-prefix strategy that returns the first legal placement it finds.
#[derive(Clone, Copy, Debug, Default)]
pub struct SimpleStrategy;

impl SimpleStrategy {
    fn find_word(board: &Board, dictionary: &Dictionary, hand: &Hand) -> Option<Word> {
        let has_tiles =
            (0..board.height()).any(|y| (0..board.width()).any(|x| board[y][x].letter.is_some()));
        let mut search = Search::new(board, dictionary, *hand);

        if !has_tiles {
            for vertical in [false, true] {
                let center = if vertical {
                    board.height() / 2
                } else {
                    board.width() / 2
                };
                let limit = if vertical {
                    board.height()
                } else {
                    board.width()
                };
                let earliest_start = center.saturating_sub(hand.len().saturating_sub(1));
                for start in earliest_start..=center {
                    if start >= limit {
                        continue;
                    }
                    let (row, col) = if vertical {
                        (start, board.width() / 2)
                    } else {
                        (board.height() / 2, start)
                    };
                    search.set_start(row, col, vertical);
                    for letter in b'a'..=b'z' {
                        if let Some(word) = search.from_rack(letter) {
                            return Some(word);
                        }
                    }
                }
            }
            return None;
        }

        for row in 0..board.height() {
            for col in 0..board.width() {
                let Some(letter) = board[row][col].letter else {
                    continue;
                };
                for vertical in [false, true] {
                    search.set_start(row, col, vertical);
                    if let Some(word) = search.from_board(letter) {
                        return Some(word);
                    }
                }
            }
        }
        None
    }
}

struct Search<'a> {
    board: &'a Board,
    dictionary: &'a Dictionary,
    hand: Hand,
    spelling: Vec<u8>,
    tiles: Vec<u8>,
    row: usize,
    col: usize,
    vertical: bool,
}

impl<'a> Search<'a> {
    fn new(board: &'a Board, dictionary: &'a Dictionary, hand: Hand) -> Self {
        Self {
            board,
            dictionary,
            hand,
            spelling: Vec::with_capacity(hand.len()),
            tiles: Vec::with_capacity(hand.len()),
            row: 0,
            col: 0,
            vertical: false,
        }
    }

    fn set_start(&mut self, row: usize, col: usize, vertical: bool) {
        self.row = row;
        self.col = col;
        self.vertical = vertical;
        self.spelling.clear();
        self.tiles.clear();
    }

    fn from_board(&mut self, letter: u8) -> Option<Word> {
        self.push_and_search(letter, letter)
    }

    fn from_rack(&mut self, letter: u8) -> Option<Word> {
        let tile = take_tile(&mut self.hand, letter)?;
        let word = self.push_and_search(letter, tile);
        self.hand.add(tile);
        word
    }

    fn push_and_search(&mut self, letter: u8, tile: u8) -> Option<Word> {
        self.spelling.push(letter);
        self.tiles.push(tile);
        let found = if self
            .dictionary
            .has_prefix(std::str::from_utf8(&self.spelling).expect("lowercase spelling"))
        {
            self.extend()
        } else {
            None
        };
        self.spelling.pop();
        self.tiles.pop();
        found
    }

    fn extend(&mut self) -> Option<Word> {
        let spelling = std::str::from_utf8(&self.spelling).expect("lowercase spelling");
        if self.dictionary.contains(spelling) {
            let tiles = std::str::from_utf8(&self.tiles).expect("rack tiles are ASCII");
            let candidate = Word::new(spelling, tiles, self.vertical, self.row, self.col)
                .expect("candidate spelling and tiles match");
            if self.board.is_valid(&candidate, self.dictionary) {
                return Some(candidate.into_owned());
            }
        }
        if self.spelling.len() == 31 {
            return None;
        }

        let index = self.spelling.len();
        let x = if self.vertical {
            self.col
        } else {
            self.col + index
        };
        let y = if self.vertical {
            self.row + index
        } else {
            self.row
        };
        if x >= self.board.width() || y >= self.board.height() {
            return None;
        }

        if let Some(letter) = self.board[y][x].letter {
            return self.push_and_search(letter, letter);
        }

        for letter in b'a'..=b'z' {
            if let Some(tile) = take_tile(&mut self.hand, letter) {
                let found = self.push_and_search(letter, tile);
                self.hand.add(tile);
                if found.is_some() {
                    return found;
                }
            }
        }
        None
    }
}

fn take_tile(hand: &mut Hand, letter: u8) -> Option<u8> {
    if hand.remove(letter) {
        Some(letter)
    } else if hand.remove(b'?') {
        Some(b'?')
    } else {
        None
    }
}

impl Strategy for SimpleStrategy {
    fn turn<'a>(
        &'a mut self,
        board: &'a Board,
        dictionary: &'a Dictionary,
        hand: &'a Hand,
        _scores: &'a [u32],
        _letter_scores: &'a [u8; 27],
        _rack_sizes: &[usize],
        _bag_size: usize,
    ) -> TurnFuture<'a> {
        Box::pin(
            async move { Self::find_word(board, dictionary, hand).map_or(Turn::Pass, Turn::Word) },
        )
    }
}
