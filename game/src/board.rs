use crate::tile::score;
use crate::{Dictionary, Word};
use std::ops::Index;

#[derive(Clone, Debug)]
pub struct Cell {
    pub word_mul: u32,
    pub letter_mul: u32,
    pub letter: Option<u8>,
    pub tile: Option<u8>,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            word_mul: 1,
            letter_mul: 1,
            letter: None,
            tile: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Board {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

impl Board {
    pub fn new(
        width: usize,
        height: usize,
        multipliers: impl IntoIterator<Item = (usize, usize, u32, u32)>,
    ) -> Self {
        let mut board = Self {
            width,
            height,
            cells: vec![Cell::default(); width.checked_mul(height).expect("board size overflow")],
        };
        for (x, y, word_mul, letter_mul) in multipliers {
            let cell = board
                .cell_mut(x, y)
                .expect("multiplier coordinate is outside board");
            cell.word_mul = word_mul;
            cell.letter_mul = letter_mul;
        }
        board
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }

    fn cell(&self, x: usize, y: usize) -> Option<&Cell> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.cells.get(y * self.width + x)
    }

    fn cell_mut(&mut self, x: usize, y: usize) -> Option<&mut Cell> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.cells.get_mut(y * self.width + x)
    }

    pub fn score<S: AsRef<str>>(&self, word: &Word<S>, letter_scores: &[u8; 27]) -> u32 {
        let tiles = word.tiles().as_bytes();
        let mut main_sum = 0u32;
        let mut main_word_multiplier = 1u32;
        let mut new_tiles = 0usize;
        let mut cross_total = 0u32;

        for (i, &tile) in tiles.iter().enumerate() {
            let (x, y) = word.coord(i);
            let cell = &self[y][x];
            if cell.letter.is_some() {
                main_sum += cell.tile.map_or(0, |t| score(t, letter_scores));
                continue;
            }

            new_tiles += 1;
            let value = score(tile, letter_scores);
            main_sum += value * cell.letter_mul;
            main_word_multiplier *= cell.word_mul;
            let cross = cross_word_score(self, x, y, word.vertical(), value, cell, letter_scores);
            cross_total += cross;
        }

        main_sum * main_word_multiplier + cross_total + if new_tiles == 7 { 50 } else { 0 }
    }

    pub fn is_valid<S: AsRef<str>>(&self, word: &Word<S>, dictionary: &Dictionary) -> bool {
        let letters = word.word().as_bytes();
        if letters.is_empty() || letters.len() > 31 || !letters.iter().all(u8::is_ascii_lowercase) {
            return false;
        }
        let (col, row) = word.coord(0);
        let start = if word.vertical() { row } else { col };
        let limit = if word.vertical() {
            self.height
        } else {
            self.width
        };
        if start
            .checked_add(letters.len())
            .is_none_or(|end| end > limit)
        {
            return false;
        }
        if word.vertical() && col >= self.width || !word.vertical() && row >= self.height {
            return false;
        }
        let before = if word.vertical() {
            row.checked_sub(1)
                .and_then(|row| self.cell(col, row))
                .and_then(|cell| cell.letter)
        } else {
            col.checked_sub(1)
                .and_then(|col| self.cell(col, row))
                .and_then(|cell| cell.letter)
        };
        let after = if word.vertical() {
            row.checked_add(letters.len())
                .and_then(|row| self.cell(col, row))
                .and_then(|cell| cell.letter)
        } else {
            col.checked_add(letters.len())
                .and_then(|col| self.cell(col, row))
                .and_then(|cell| cell.letter)
        };
        if before.is_some() || after.is_some() {
            return false;
        }

        let mut new_tiles = 0;
        let mut connected = false;
        let board_has_tiles = self.cells.iter().any(|cell| cell.letter.is_some());
        for (i, &letter) in letters.iter().enumerate() {
            let (x, y) = word.coord(i);
            let cell = &self[y][x];
            match cell.letter {
                Some(existing) if existing == letter => connected = true,
                Some(_) => return false,
                None => {
                    new_tiles += 1;
                    if adjacent_existing(self, x, y) {
                        connected = true;
                    }
                }
            }
        }
        if new_tiles == 0 {
            return false;
        }
        if !dictionary.contains(word.word()) {
            return false;
        }
        for (i, &letter) in letters.iter().enumerate() {
            let (x, y) = word.coord(i);
            if self[y][x].letter.is_none()
                && let Some(cross) = cross_word(self, x, y, word.vertical(), letter)
                && !dictionary.contains(std::str::from_utf8(&cross).expect("lowercase cross word"))
            {
                return false;
            }
        }
        if !board_has_tiles {
            let center = (self.width / 2, self.height / 2);
            let covers_center = (0..letters.len()).any(|i| word.coord(i) == center);
            if !covers_center {
                return false;
            }
        } else if !connected {
            return false;
        }
        true
    }

    pub(crate) fn insert<S: AsRef<str>>(&mut self, word: &Word<S>) {
        for (i, &letter) in word.word().as_bytes().iter().enumerate() {
            let (x, y) = word.coord(i);
            let cell = self
                .cell_mut(x, y)
                .expect("validated placement is in bounds");
            if cell.letter.is_none() {
                cell.letter = Some(letter);
                cell.tile = Some(word.tiles().as_bytes()[i]);
            }
        }
    }
}

impl Index<usize> for Board {
    type Output = [Cell];

    fn index(&self, row: usize) -> &Self::Output {
        assert!(row < self.height, "board row is outside board");
        let start = row * self.width;
        &self.cells[start..start + self.width]
    }
}

impl Default for Board {
    fn default() -> Self {
        const TW: &[(usize, usize)] = &[
            (0, 0),
            (7, 0),
            (14, 0),
            (0, 7),
            (14, 7),
            (0, 14),
            (7, 14),
            (14, 14),
        ];
        const DW: &[(usize, usize)] = &[
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (10, 10),
            (11, 11),
            (12, 12),
            (13, 13),
            (13, 1),
            (12, 2),
            (11, 3),
            (10, 4),
            (4, 10),
            (3, 11),
            (2, 12),
            (1, 13),
            (7, 7),
        ];
        const TL: &[(usize, usize)] = &[
            (5, 1),
            (9, 1),
            (1, 5),
            (5, 5),
            (9, 5),
            (13, 5),
            (1, 9),
            (5, 9),
            (9, 9),
            (13, 9),
            (5, 13),
            (9, 13),
        ];
        const DL: &[(usize, usize)] = &[
            (3, 0),
            (11, 0),
            (6, 2),
            (8, 2),
            (0, 3),
            (7, 3),
            (14, 3),
            (2, 6),
            (6, 6),
            (8, 6),
            (12, 6),
            (3, 7),
            (11, 7),
            (2, 8),
            (6, 8),
            (8, 8),
            (12, 8),
            (0, 11),
            (7, 11),
            (14, 11),
            (6, 12),
            (8, 12),
            (3, 14),
            (11, 14),
        ];
        let mut multipliers = Vec::new();
        for &(x, y) in TW {
            multipliers.push((x, y, 3, 1));
        }
        for &(x, y) in DW {
            multipliers.push((x, y, 2, 1));
        }
        for &(x, y) in TL {
            multipliers.push((x, y, 1, 3));
        }
        for &(x, y) in DL {
            multipliers.push((x, y, 1, 2));
        }
        Self::new(15, 15, multipliers)
    }
}

fn adjacent_existing(board: &Board, x: usize, y: usize) -> bool {
    [(0isize, -1isize), (1, 0), (0, 1), (-1, 0)]
        .iter()
        .any(|&(dx, dy)| {
            let nx = x as isize + dx;
            let ny = y as isize + dy;
            nx >= 0
                && ny >= 0
                && (nx as usize) < board.width
                && (ny as usize) < board.height
                && board[ny as usize][nx as usize].letter.is_some()
        })
}

fn cross_word(
    board: &Board,
    x: usize,
    y: usize,
    main_vertical: bool,
    letter: u8,
) -> Option<Vec<u8>> {
    let (dx, dy) = if main_vertical {
        (1isize, 0isize)
    } else {
        (0, 1)
    };
    let mut before = Vec::new();
    let (mut cx, mut cy) = (x as isize - dx, y as isize - dy);
    while cx >= 0 && cy >= 0 && (cx as usize) < board.width && (cy as usize) < board.height {
        let Some(existing) = board[cy as usize][cx as usize].letter else {
            break;
        };
        before.push(existing);
        cx -= dx;
        cy -= dy;
    }
    let (after_x, after_y) = (x as isize + dx, y as isize + dy);
    let after_exists = after_x >= 0
        && after_y >= 0
        && (after_x as usize) < board.width
        && (after_y as usize) < board.height
        && board[after_y as usize][after_x as usize].letter.is_some();
    if before.is_empty() && !after_exists {
        return None;
    }
    before.reverse();
    let mut word = before;
    word.push(letter);
    let (mut cx, mut cy) = (x as isize + dx, y as isize + dy);
    while cx >= 0 && cy >= 0 && (cx as usize) < board.width && (cy as usize) < board.height {
        let Some(existing) = board[cy as usize][cx as usize].letter else {
            break;
        };
        word.push(existing);
        cx += dx;
        cy += dy;
    }
    Some(word)
}

fn cross_word_score(
    board: &Board,
    x: usize,
    y: usize,
    main_vertical: bool,
    new_value: u32,
    cell: &Cell,
    scoring: &[u8; 27],
) -> u32 {
    let (dx, dy) = if main_vertical {
        (1isize, 0isize)
    } else {
        (0, 1)
    };
    let mut sum = new_value * cell.letter_mul;
    let mut count = 0;
    for direction in [-1isize, 1] {
        let mut step = 1isize;
        loop {
            let nx = x as isize + dx * step * direction;
            let ny = y as isize + dy * step * direction;
            if nx < 0 || ny < 0 || (nx as usize) >= board.width || (ny as usize) >= board.height {
                break;
            }
            if board[ny as usize][nx as usize].letter.is_none() {
                break;
            }
            sum += board[ny as usize][nx as usize]
                .tile
                .map_or(0, |t| score(t, scoring));
            count += 1;
            step += 1;
        }
    }
    if count == 0 { 0 } else { sum * cell.word_mul }
}
