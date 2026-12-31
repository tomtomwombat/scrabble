pub mod board;
pub use board::Board;
pub mod dictionary;
pub use dictionary::{Dictionary, load_words};
pub mod executor;
pub use executor::block_on;
pub mod hand;
pub use hand::Hand;
pub mod strategy;
pub use strategy::{Strategy, Turn, TurnFuture};
pub mod simple;
pub use simple::SimpleStrategy;
pub mod tile;
pub use tile::{STANDARD_LETTER_SCORES, STANDARD_TILE_COUNTS};
pub mod word;
pub use word::{Word, WordError};

use std::future::Future;
use std::pin::Pin;
pub type HandFuture<'a> = Pin<Box<dyn Future<Output = Hand> + Send + 'a>>;

pub trait Admin: Send {
    /// Report which tiles this player physically drew.
    fn draw<'a>(&'a mut self, player_index: usize) -> HandFuture<'a>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnOutcome {
    Played { player: usize, score: u32 },
    Exchanged { player: usize },
    Passed { player: usize },
    Ended { player: usize },
    Invalid { player: usize },
    Finished,
}

pub struct Game {
    board: Board,
    strategies: Vec<Box<dyn Strategy>>,
    hands: Vec<Hand>,
    scores: Vec<u32>,
    bag: Hand,
    letter_scores: [u8; 27],
    dictionary: Dictionary,
    admin: Option<Box<dyn Admin>>,
    current_player: usize,
    consecutive_passes: usize,
    finished: bool,
}

impl Game {
    pub fn new_standard(
        board: Board,
        strategies: Vec<Box<dyn Strategy>>,
        letter_scores: [u8; 27],
        dictionary: Dictionary,
    ) -> Self {
        let mut bag = standard_bag();
        let mut hands = vec![Hand::default(); strategies.len()];
        for hand in &mut hands {
            let drawn = draw_random(&mut bag, 7);
            for index in 0..27usize {
                hand[index] += drawn[index];
            }
        }
        Self::new(board, strategies, hands, bag, letter_scores, dictionary)
    }

    /// Construct a game whose initial racks and later draws are supplied by an
    /// external physical-bag controller.
    pub fn new_physical(
        board: Board,
        strategies: Vec<Box<dyn Strategy>>,
        letter_scores: [u8; 27],
        dictionary: Dictionary,
        admin: Box<dyn Admin>,
    ) -> Self {
        let hands = vec![Hand::default(); strategies.len()];
        let mut game = Self::new(
            board,
            strategies,
            hands,
            Hand::default(),
            letter_scores,
            dictionary,
        );
        game.admin = Some(admin);
        game
    }

    /// Deal starting racks. Call once after `new_physical`.
    pub async fn deal(&mut self) {
        for player in 0..self.hands.len() {
            self.refill(player).await;
        }
    }

    pub fn new(
        board: Board,
        strategies: Vec<Box<dyn Strategy>>,
        hands: Vec<Hand>,
        bag: Hand,
        letter_scores: [u8; 27],
        dictionary: Dictionary,
    ) -> Self {
        assert!(!strategies.is_empty(), "a game needs at least one strategy");
        assert_eq!(
            strategies.len(),
            hands.len(),
            "each strategy needs one hand"
        );
        let players = strategies.len();
        Self {
            board,
            strategies,
            hands,
            scores: vec![0; players],
            bag,
            letter_scores,
            dictionary,
            admin: None,
            current_player: 0,
            consecutive_passes: 0,
            finished: false,
        }
    }

    pub fn set_admin(&mut self, admin: Box<dyn Admin>) {
        self.admin = Some(admin);
    }

    pub fn board(&self) -> &Board {
        &self.board
    }
    pub fn scores(&self) -> &[u32] {
        &self.scores
    }
    pub fn hand(&self, player: usize) -> Option<&Hand> {
        self.hands.get(player)
    }
    pub fn hands(&self) -> &[Hand] {
        &self.hands
    }
    pub fn bag_size(&self) -> usize {
        self.bag.len()
    }
    pub fn current_player(&self) -> usize {
        self.current_player
    }

    /// Ask the current strategy for one turn and apply it. Human strategies can
    /// await input here while a TUI continues running its event loop elsewhere.
    pub async fn turn(&mut self) -> TurnOutcome {
        if self.finished {
            return TurnOutcome::Finished;
        }
        let player = self.current_player;
        let turn = {
            let board = &self.board;
            let dictionary = &self.dictionary;
            let hand = &self.hands[player];
            let scores = &self.scores;
            let letter_scores = &self.letter_scores;
            let rack_sizes: Vec<usize> = self.hands.iter().map(Hand::len).collect();
            self.strategies[player]
                .turn(
                    board,
                    dictionary,
                    hand,
                    scores,
                    letter_scores,
                    &rack_sizes,
                    self.bag.len(),
                )
                .await
        };

        match turn {
            Turn::Word(word) => {
                if !self.board.is_valid(&word, &self.dictionary)
                    || !pay_for_word(&self.board, &word, &mut self.hands[player])
                {
                    return TurnOutcome::Invalid { player };
                }
                let score = self.board.score(&word, &self.letter_scores);
                self.board.insert(&word);
                self.scores[player] = self.scores[player].saturating_add(score);
                self.consecutive_passes = 0;
                self.refill(player).await;
                self.notify_others(&Turn::Word(word), player);
                if self.admin.is_none() && self.bag.is_empty() && self.hands[player].is_empty() {
                    self.finish(player);
                } else {
                    self.advance_player();
                }
                TurnOutcome::Played { player, score }
            }
            Turn::Exchange(exchange) => {
                let amount = exchange.len();
                if !self.hands[player].contains(&exchange)
                    || (self.admin.is_none() && amount > 0 && self.bag.len() < 7)
                {
                    return TurnOutcome::Invalid { player };
                }
                // Standard US rules draw replacements before returning the
                // exchanged tiles, so they cannot be drawn back immediately.
                let replacement = self.draw(player, amount).await;
                for i in 0..27usize {
                    self.hands[player][i] -= exchange[i];
                    if self.admin.is_none() {
                        self.bag[i] += exchange[i];
                    }
                    self.hands[player][i] += replacement[i];
                }
                self.notify_others(&Turn::Exchange(exchange), player);
                self.consecutive_passes = 0;
                self.advance_player();
                TurnOutcome::Exchanged { player }
            }
            Turn::Pass => {
                self.notify_others(&Turn::Pass, player);
                self.consecutive_passes += 1;
                self.advance_player();
                if self.consecutive_passes >= self.strategies.len() {
                    self.finish_after_passes();
                }
                TurnOutcome::Passed { player }
            }
            Turn::End => {
                self.finish(player);
                self.notify_others(&Turn::End, player);
                TurnOutcome::Ended { player }
            }
        }
    }

    pub async fn play(&mut self) {
        while !self.finished {
            let _ = self.turn().await;
        }
    }

    fn notify_others(&mut self, turn: &Turn, player: usize) {
        for (index, strategy) in self.strategies.iter_mut().enumerate() {
            if index != player {
                strategy.notify(&self.board, turn, player);
            }
        }
    }

    fn advance_player(&mut self) {
        self.current_player = (self.current_player + 1) % self.strategies.len();
    }

    fn finish(&mut self, finisher: usize) {
        self.finished = true;
        let rack_values: Vec<u32> = self
            .hands
            .iter()
            .map(|hand| rack_value(hand, &self.letter_scores))
            .collect();
        if self.hands[finisher].iter().all(|&count| count == 0) {
            for (i, value) in rack_values.iter().enumerate() {
                if i != finisher {
                    self.scores[i] = self.scores[i].saturating_sub(*value);
                } else {
                    self.scores[i] = self.scores[i].saturating_add(
                        rack_values
                            .iter()
                            .enumerate()
                            .filter(|(j, _)| *j != finisher)
                            .map(|(_, v)| *v)
                            .sum(),
                    );
                }
            }
        } else {
            self.scores[finisher] = self.scores[finisher].saturating_sub(rack_values[finisher]);
        }
    }

    fn finish_after_passes(&mut self) {
        for (score, hand) in self.scores.iter_mut().zip(&self.hands) {
            *score = score.saturating_sub(rack_value(hand, &self.letter_scores));
        }
        self.finished = true;
    }

    async fn refill(&mut self, player: usize) {
        let count = 7usize.saturating_sub(self.hands[player].len());
        let drawn = self.draw(player, count).await;
        for i in 0..27usize {
            self.hands[player][i] += drawn[i];
        }
    }

    async fn draw(&mut self, player: usize, count: usize) -> Hand {
        if count == 0 {
            return Hand::default();
        }
        if self.admin.is_some() {
            return self
                .admin
                .as_mut()
                .expect("admin is present")
                .draw(player)
                .await;
        }
        draw_random(&mut self.bag, count)
    }
}

fn standard_bag() -> Hand {
    let mut bag = Hand::default();
    for (index, &count) in STANDARD_TILE_COUNTS.iter().enumerate() {
        bag[index] = count;
    }
    bag
}

fn draw_random(bag: &mut Hand, count: usize) -> Hand {
    let mut drawn = Hand::default();
    for _ in 0..count {
        let total = bag.len();
        if total == 0 {
            break;
        }
        let mut pick = fastrand::usize(0..total);
        for index in 0..27usize {
            if pick < bag[index] as usize {
                bag[index] -= 1;
                drawn[index] += 1;
                break;
            }
            pick -= bag[index] as usize;
        }
    }
    drawn
}

/// Returns false if the hand cannot pay for the word
fn pay_for_word<S: AsRef<str>>(board: &Board, word: &Word<S>, hand: &mut Hand) -> bool {
    let orig = *hand;
    for (i, tile) in word.tiles().bytes().enumerate() {
        let (x, y) = word.coord(i);
        if board[y][x].letter.is_some() {
            continue;
        }
        if !hand.remove(tile) {
            *hand = orig;
            return false;
        }
    }
    true
}

fn rack_value(hand: &Hand, letter_scores: &[u8; 27]) -> u32 {
    (0..26)
        .map(|i| hand[i] as u32 * letter_scores[i] as u32)
        .sum()
}
