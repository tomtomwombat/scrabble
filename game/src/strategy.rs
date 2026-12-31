use std::future::Future;
use std::pin::Pin;

use crate::{Board, Dictionary, Hand, Word};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Turn {
    Word(Word),
    /// The counts are the tiles to exchange.
    Exchange(Hand),
    /// Skip this turn without exchanging tiles.
    Pass,
    End,
}

pub type TurnFuture<'a> = Pin<Box<dyn Future<Output = Turn> + Send + 'a>>;

pub trait Strategy: Send {
    fn turn<'a>(
        &'a mut self,
        board: &'a Board,
        dictionary: &'a Dictionary,
        hand: &'a Hand,
        // Opponents' rack sizes are public; their tile identities are not.
        scores: &'a [u32],
        letter_scores: &'a [u8; 27],
        rack_sizes: &[usize],
        bag_size: usize,
    ) -> TurnFuture<'a>;

    /// Called after another player's action. `rack_sizes` is indexed by player
    /// and exposes rack counts without revealing tile identities.
    fn notify(&mut self, _board: &Board, _turn: &Turn, _player_index: usize) {}
}
