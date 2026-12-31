use game::{
    Board, Dictionary, Game, Hand, STANDARD_LETTER_SCORES, Strategy, Turn, TurnFuture, TurnOutcome,
    Word, block_on, load_words,
};
use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use strategies::{StrategyContext, StrategyProvider};

#[derive(Debug)]
struct Args {
    dictionary: PathBuf,
    seed: Option<u64>,
    command: Command,
}

#[derive(Debug)]
enum Command {
    /// List the available player names.
    Strategies,
    /// Check one or more lowercase words against the game dictionary.
    Contains { words: Vec<String> },
    /// Run a game with the requested players. `human` uses the turn prompt.
    Play {
        players: Vec<String>,
        max_turns: usize,
    },
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, Box<dyn Error>> {
    let mut args = args.into_iter().peekable();
    let mut dictionary = PathBuf::from("words.txt");
    let mut seed = None;
    let mut positional = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--dictionary" {
            dictionary = args
                .next()
                .map(PathBuf::from)
                .ok_or("--dictionary needs a path")?;
        } else if arg == "--seed" {
            seed = Some(args.next().ok_or("--seed needs an integer")?.parse()?);
        } else if arg == "--help" || arg == "-h" {
            print_help();
            std::process::exit(0);
        } else {
            positional.push(arg);
        }
    }
    let Some(command) = positional.first().map(String::as_str) else {
        return Err("missing command (try --help)".into());
    };
    let rest = &positional[1..];
    let command = match command {
        "strategies" if rest.is_empty() => Command::Strategies,
        "contains" if !rest.is_empty() => Command::Contains {
            words: rest.to_vec(),
        },
        "play" => {
            let mut players = vec!["human".to_owned()];
            let mut max_turns = 100usize;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--players" => {
                        i += 1;
                        players = rest
                            .get(i)
                            .ok_or("--players needs comma-separated names")?
                            .split(',')
                            .map(str::to_owned)
                            .collect();
                    }
                    "--max-turns" => {
                        i += 1;
                        max_turns = rest.get(i).ok_or("--max-turns needs a value")?.parse()?;
                    }
                    other => return Err(format!("unknown play argument `{other}`").into()),
                }
                i += 1;
            }
            if players.iter().any(String::is_empty) {
                return Err("player names cannot be empty".into());
            }
            Command::Play { players, max_turns }
        }
        other => return Err(format!("unknown command `{other}` (try --help)").into()),
    };
    Ok(Args {
        dictionary,
        seed,
        command,
    })
}

fn print_help() {
    println!(
        "client_cli — Scrabble development and debugging tool\n\n\
         Usage:\n\
         \x20 client_cli [--dictionary PATH] strategies\n\
         \x20 client_cli [--dictionary PATH] contains WORD...\n\
         \x20 client_cli [--dictionary PATH] play [--players human] [--max-turns N]\n\n\
         Human turn commands: play WORD ROW COL h|v [blank-indexes], exchange TILES, pass, end.\n\
         Coordinates and blank indexes are zero-based. Use ? for rack blanks."
    );
}

pub fn run_with(provider: &dyn StrategyProvider) -> Result<(), Box<dyn Error>> {
    parse_args(std::env::args().skip(1)).and_then(|args| run(args, provider))
}

fn run(args: Args, provider: &dyn StrategyProvider) -> Result<(), Box<dyn Error>> {
    match args.command {
        Command::Strategies => {
            println!("human");
            for name in provider.names() {
                println!("{name}");
            }
        }
        Command::Contains { words } => {
            let word_list = load_words(&args.dictionary)?;
            let dictionary = Dictionary::from_words(word_list.iter());
            for word in words {
                println!(
                    "{} {}",
                    if dictionary.contains(&word) {
                        "yes"
                    } else {
                        "no"
                    },
                    word
                );
            }
        }
        Command::Play { players, max_turns } => {
            let seed = args.seed.unwrap_or_else(|| fastrand::u64(..));
            let word_list = load_words(&args.dictionary)?;
            let dictionary = Dictionary::from_words(word_list.iter());
            let context = StrategyContext::new(Arc::<[String]>::from(word_list));
            let mut strategies: Vec<Box<dyn Strategy>> = Vec::new();
            for name in &players {
                if name == "human" {
                    strategies.push(Box::new(CliHuman));
                } else {
                    strategies.push(provider.create(name, &context)?);
                }
            }
            fastrand::seed(seed);
            println!("seed: {seed}");

            let mut game = Game::new_standard(
                Board::default(),
                strategies,
                STANDARD_LETTER_SCORES,
                dictionary,
            );
            println!(
                "players: {}; dictionary words: {}",
                players.join(", "),
                context.words.len()
            );
            for turn_index in 0..max_turns {
                print_state(&game, &players);
                let outcome = block_on(game.turn());
                println!("turn {}: {outcome:?}", turn_index + 1);
                match outcome {
                    TurnOutcome::Finished | TurnOutcome::Ended { .. } => break,
                    TurnOutcome::Invalid { .. } => {
                        if players[game.current_player()] != "human" {
                            return Err(format!(
                                "strategy `{}` returned an invalid turn",
                                players[game.current_player()]
                            )
                            .into());
                        }
                    }
                    TurnOutcome::Played { .. }
                    | TurnOutcome::Exchanged { .. }
                    | TurnOutcome::Passed { .. } => {}
                }
            }
            print_state(&game, &players);
        }
    }
    Ok(())
}

fn parse_rack(text: &str) -> Result<Hand, io::Error> {
    if !text
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte == b'?')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "rack accepts lowercase a-z and ? for blank tiles",
        ));
    }
    Ok(text.into())
}

fn print_state(game: &Game, players: &[String]) {
    println!("\nboard:");
    for y in 0..game.board().height() {
        for x in 0..game.board().width() {
            match game.board()[y][x].letter {
                Some(letter) => print!("{} ", letter as char),
                None => print!(". "),
            }
        }
        println!();
    }
    println!(
        "scores: {:?}; bag: {} tiles",
        game.scores(),
        game.bag_size()
    );
    for (index, (name, hand)) in players.iter().zip(game.hands()).enumerate() {
        println!("player {index} ({name}): {}", hand.to_string());
    }
    println!("current: {}", game.current_player());
}

struct CliHuman;

impl Strategy for CliHuman {
    fn turn<'a>(
        &'a mut self,
        _board: &'a Board,
        _dictionary: &'a Dictionary,
        hand: &'a Hand,
        _scores: &'a [u32],
        _letter_scores: &'a [u8; 27],
        _: &[usize],
        _: usize,
    ) -> TurnFuture<'a> {
        Box::pin(async move {
            loop {
                print!(
                    "rack {} | turn (play WORD ROW COL h|v [blank-indexes], exchange TILES, pass, end): ",
                    hand.to_string()
                );
                let _ = io::stdout().flush();
                let mut input = String::new();
                if io::stdin().read_line(&mut input).is_err() {
                    return Turn::End;
                }
                match parse_turn(&input) {
                    Ok(turn) => return turn,
                    Err(error) => eprintln!("{error}"),
                }
            }
        })
    }
}

fn parse_turn(input: &str) -> Result<Turn, String> {
    let tokens: Vec<_> = input.split_whitespace().collect();
    match tokens.as_slice() {
        ["pass"] => Ok(Turn::Pass),
        ["end"] => Ok(Turn::End),
        ["exchange", letters] => Ok(Turn::Exchange(
            parse_rack(letters).map_err(|error| error.to_string())?,
        )),
        ["play", text, row, col, direction] | ["play", text, row, col, direction, _] => {
            let row = row
                .parse()
                .map_err(|_| "row must be a zero-based integer")?;
            let col = col
                .parse()
                .map_err(|_| "column must be a zero-based integer")?;
            let vertical = match *direction {
                "v" => true,
                "h" => false,
                _ => return Err("direction must be `h` or `v`".into()),
            };
            if text.is_empty()
                || text.len() > 31
                || !text.bytes().all(|byte| byte.is_ascii_lowercase())
            {
                return Err("word must contain 1 to 31 lowercase ASCII letters".into());
            }
            let mut tiles = text.as_bytes().to_vec();
            if let Some(blank_positions) = tokens.get(5)
                && !blank_positions.is_empty()
            {
                for position in blank_positions.split(',') {
                    let index: usize = position
                        .parse()
                        .map_err(|_| "blank indexes must be comma-separated integers")?;
                    if index >= tiles.len() {
                        return Err("blank index is outside the word".into());
                    }
                    tiles[index] = b'?';
                }
            }
            let tiles = String::from_utf8(tiles).expect("ASCII word tiles");
            Ok(Turn::Word(
                Word::new((*text).to_owned(), tiles, vertical, row, col)
                    .map_err(|error| error.to_string())?,
            ))
        }
        _ => Err(
            "use `play WORD ROW COL h|v [blank-indexes]`, `exchange TILES`, `pass`, or `end`"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_regular_play() {
        let Turn::Word(word) = parse_turn("play cat 7 7 h").unwrap() else {
            panic!("expected a word turn");
        };
        assert_eq!(word.word(), "cat");
        assert!(!word.vertical());
        assert_eq!((word.row(), word.col()), (7, 7));
    }

    #[test]
    fn parses_blank_indexes_and_pass() {
        let Turn::Word(word) = parse_turn("play cat 7 7 h 2").unwrap() else {
            panic!("expected a word turn");
        };
        assert!(word.tiles().as_bytes()[2] == b'?');
        assert!(matches!(parse_turn("pass"), Ok(Turn::Pass)));
    }
}
