use crossterm::event::{self, Event, KeyCode, KeyEventKind, MouseButton, MouseEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use game::{
    Admin, Board, Dictionary, Game, Hand, HandFuture, STANDARD_LETTER_SCORES, Strategy, Turn,
    TurnFuture, TurnOutcome, Word, block_on, load_words,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::{Frame, Terminal};
use std::error::Error;
use std::io::{self, Stdout};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use strategies::{StrategyContext, StrategyProvider};

const PALETTE: [Color; 10] = [
    Color::Rgb(0x5e, 0x4f, 0xa2),
    Color::Rgb(0x32, 0x88, 0xbd),
    Color::Rgb(0x66, 0xc2, 0xa5),
    Color::Rgb(0xab, 0xdd, 0xa4),
    Color::Rgb(0xe6, 0xf5, 0x98),
    Color::Rgb(0xfe, 0xe0, 0x8b),
    Color::Rgb(0xfd, 0xae, 0x61),
    Color::Rgb(0xf4, 0x6d, 0x43),
    Color::Rgb(0xd5, 0x3e, 0x4f),
    Color::Rgb(0x9e, 0x01, 0x42),
];
const EMPTY_CELL: Color = Color::Rgb(25, 27, 31);
const CELL_WIDTH: u16 = 2;
const CELL_STEP: u16 = 3;

#[derive(Debug)]
struct Args {
    dictionary: PathBuf,
    players: Vec<String>,
    online: bool,
    seed: Option<u64>,
    max_turns: usize,
}

pub fn run_with(provider: &dyn StrategyProvider) -> Result<(), Box<dyn Error>> {
    run(parse_args(std::env::args().skip(1)), provider)
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Args {
    let mut args = args.into_iter();
    let mut result = Args {
        dictionary: PathBuf::from("words.txt"),
        players: vec!["human".into()],
        online: false,
        seed: None,
        max_turns: 100,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dictionary" => {
                result.dictionary = args
                    .next()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| usage_error("--dictionary needs a path"));
            }
            "--players" => {
                result.players = args
                    .next()
                    .unwrap_or_else(|| usage_error("--players needs comma-separated names"))
                    .split(',')
                    .map(str::to_owned)
                    .collect();
            }
            "--max-turns" => {
                result.max_turns = args
                    .next()
                    .unwrap_or_else(|| usage_error("--max-turns needs an integer"))
                    .parse()
                    .unwrap_or_else(|_| usage_error("--max-turns must be an integer"));
            }
            "--seed" => {
                result.seed = Some(
                    args.next()
                        .unwrap_or_else(|| usage_error("--seed needs an integer"))
                        .parse()
                        .unwrap_or_else(|_| usage_error("--seed must be an integer")),
                );
            }
            "--online" => result.online = true,
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            other => usage_error(&format!("unknown argument `{other}`")),
        }
    }
    if result.players.iter().any(String::is_empty) {
        usage_error("player names cannot be empty");
    }
    result
}

fn usage_error(message: &str) -> ! {
    eprintln!("{message}\n\ntry `client_tui --help`");
    std::process::exit(2)
}

fn print_help() {
    println!(
        "client_tui — Scrabble game for human players\n\n\
         Usage: client_tui [--players human] [--online] [--dictionary PATH] [--seed N] [--max-turns N]\n\n\
         Default mode is physical: starting racks and replenishment are entered with draw commands.\n\
         --online lets the game deal tiles and displays the rack when exactly one human is playing."
    );
}

fn run(args: Args, provider: &dyn StrategyProvider) -> Result<(), Box<dyn Error>> {
    if args.online
        && args
            .players
            .iter()
            .filter(|player| *player == "human")
            .count()
            > 1
    {
        return Err("online mode supports at most one human player".into());
    }
    let seed = args.seed.unwrap_or_else(|| fastrand::u64(..));
    let word_list = load_words(&args.dictionary)?;
    let dictionary = Dictionary::from_words(word_list.iter());
    let context = StrategyContext::new(Arc::<[String]>::from(word_list));
    let human_count = args
        .players
        .iter()
        .filter(|player| *player == "human")
        .count();
    let terminal = (human_count > 0)
        .then(|| TerminalSession::new().map(|session| Arc::new(Mutex::new(session))))
        .transpose()?;
    let last_error = Arc::new(Mutex::new(None));
    let mut strategies: Vec<Box<dyn Strategy>> = Vec::new();
    for (index, name) in args.players.iter().enumerate() {
        if name == "human" {
            strategies.push(Box::new(HumanStrategy {
                player_index: index,
                show_hand: args.online && human_count == 1,
                terminal: Arc::clone(terminal.as_ref().expect("human terminal exists")),
                last_error: Arc::clone(&last_error),
            }));
        } else {
            strategies.push(provider.create(name, &context)?);
        }
    }
    fastrand::seed(seed);
    println!("seed: {seed}");

    let mut game = if human_count > 0 && !args.online {
        Game::new_physical(
            Board::default(),
            strategies,
            STANDARD_LETTER_SCORES,
            dictionary,
            Box::new(PhysicalDraws {
                terminal: Arc::clone(terminal.as_ref().expect("human terminal exists")),
                last_error: Arc::clone(&last_error),
            }),
        )
    } else {
        Game::new_standard(
            Board::default(),
            strategies,
            STANDARD_LETTER_SCORES,
            dictionary,
        )
    };
    if human_count > 0 && !args.online {
        block_on(game.deal());
    }

    for _ in 0..args.max_turns {
        match block_on(game.turn()) {
            TurnOutcome::Ended { .. } | TurnOutcome::Finished => break,
            TurnOutcome::Invalid { player } => {
                *last_error.lock().expect("error state lock") = Some(format!(
                    "Player {player}: move is invalid or uses tiles not in the rack."
                ));
            }
            TurnOutcome::Played { .. }
            | TurnOutcome::Exchanged { .. }
            | TurnOutcome::Passed { .. } => {
                *last_error.lock().expect("error state lock") = None;
            }
        }
    }
    if human_count == 0 {
        println!("scores: {:?}", game.scores());
        println!("bag: {} tiles", game.bag_size());
    }
    Ok(())
}

struct HumanStrategy {
    player_index: usize,
    show_hand: bool,
    terminal: Arc<Mutex<TerminalSession>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl Strategy for HumanStrategy {
    fn turn<'a>(
        &'a mut self,
        board: &'a Board,
        _dictionary: &'a Dictionary,
        hand: &'a Hand,
        scores: &'a [u32],
        letter_scores: &'a [u8; 27],
        _rack_sizes: &[usize],
        _bag_size: usize,
    ) -> TurnFuture<'a> {
        let player_index = self.player_index;
        let show_hand = self.show_hand;
        let terminal = Arc::clone(&self.terminal);
        let last_error = Arc::clone(&self.last_error);
        Box::pin(async move {
            with_terminal(&terminal, |terminal| {
                run_turn_ui(
                    terminal,
                    RenderState {
                        board,
                        hand,
                        scores,
                        letter_scores,
                        player_index,
                        show_hand,
                    },
                    &last_error,
                )
            })
            .unwrap_or_else(|error| panic!("terminal input failed: {error}"))
        })
    }
}

struct PhysicalDraws {
    terminal: Arc<Mutex<TerminalSession>>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl Admin for PhysicalDraws {
    fn draw<'a>(&'a mut self, player_index: usize) -> HandFuture<'a> {
        let terminal = Arc::clone(&self.terminal);
        let last_error = Arc::clone(&self.last_error);
        Box::pin(async move {
            with_terminal(&terminal, |terminal| {
                run_draw_ui(terminal, player_index, &last_error)
            })
            .unwrap_or_else(|error| panic!("terminal draw input failed: {error}"))
        })
    }
}

fn with_terminal<T>(
    terminal: &Arc<Mutex<TerminalSession>>,
    action: impl FnOnce(&mut TerminalSession) -> T,
) -> T {
    action(&mut terminal.lock().expect("terminal session lock"))
}

struct TerminalSession {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalSession {
    fn new() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(error) = execute!(
            stdout,
            EnterAlternateScreen,
            crossterm::event::EnableMouseCapture
        ) {
            let _ = disable_raw_mode();
            return Err(error);
        }
        let terminal = match Terminal::new(CrosstermBackend::new(stdout)) {
            Ok(terminal) => terminal,
            Err(error) => {
                let _ = disable_raw_mode();
                let _ = execute!(
                    io::stdout(),
                    LeaveAlternateScreen,
                    crossterm::event::DisableMouseCapture
                );
                return Err(error);
            }
        };
        Ok(Self { terminal })
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(
            self.terminal.backend_mut(),
            LeaveAlternateScreen,
            crossterm::event::DisableMouseCapture
        );
        let _ = self.terminal.show_cursor();
    }
}

#[derive(Default)]
struct TurnInput {
    text: String,
    selected: Option<(usize, usize)>,
    vertical: bool,
    error: Option<String>,
}

#[derive(Clone, Copy)]
struct UiAreas {
    board_inner: Rect,
    horizontal_button: Rect,
    vertical_button: Rect,
}

#[derive(Clone, Copy)]
struct RenderState<'a> {
    board: &'a Board,
    hand: &'a Hand,
    scores: &'a [u32],
    letter_scores: &'a [u8; 27],
    player_index: usize,
    show_hand: bool,
}

fn run_turn_ui(
    session: &mut TerminalSession,
    state: RenderState<'_>,
    last_error: &Mutex<Option<String>>,
) -> io::Result<Turn> {
    let board = state.board;
    let mut input = TurnInput::default();
    loop {
        let mut areas = None;
        let shown_error = last_error.lock().expect("error state lock").clone();
        session.terminal.draw(|frame| {
            areas = Some(render_turn(frame, state, &input, shown_error.as_deref()));
        })?;
        let areas = areas.expect("render callback ran");
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                KeyCode::Esc => return Ok(Turn::End),
                KeyCode::F(5) => return Ok(Turn::Pass),
                KeyCode::Enter => match input.selected {
                    Some((x, y)) => match parse_word_entry(&input.text, x, y, input.vertical) {
                        Ok(word) => return Ok(Turn::Word(word)),
                        Err(error) => input.error = Some(error),
                    },
                    None => input.error = Some("click a board cell to choose the start".into()),
                },
                KeyCode::Backspace => {
                    input.text.pop();
                    input.error = None;
                }
                KeyCode::Char(c) if c.is_ascii_alphanumeric() || "[]".contains(c) => {
                    input.text.push(c);
                    input.error = None;
                }
                _ => {}
            },
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                if let Some((x, y)) = board_position(areas, mouse.column, mouse.row, board) {
                    input.selected = Some((x, y));
                } else if contains(areas.horizontal_button, mouse.column, mouse.row) {
                    input.vertical = false;
                } else if contains(areas.vertical_button, mouse.column, mouse.row) {
                    input.vertical = true;
                }
            }
            _ => {}
        }
    }
}

fn render_turn(
    frame: &mut Frame,
    state: RenderState<'_>,
    input: &TurnInput,
    last_error: Option<&str>,
) -> UiAreas {
    let RenderState {
        board,
        hand,
        scores,
        letter_scores,
        player_index,
        show_hand,
    } = state;
    let main = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(17), Constraint::Length(6)])
        .split(frame.area());
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(47), Constraint::Length(30)])
        .split(main[0]);

    let board_block = Block::default()
        .borders(Borders::ALL)
        .title(" Board ")
        .border_style(Style::default().fg(PALETTE[1]));
    let board_inner = board_block.inner(columns[0]);
    frame.render_widget(board_block, columns[0]);
    draw_board(frame, board, board_inner, input.selected);
    draw_sidebar(frame, columns[1], scores, letter_scores, hand, show_hand);

    let input_block = Block::default()
        .borders(Borders::ALL)
        .title(" Turn ")
        .border_style(Style::default().fg(PALETTE[2]));
    let input_inner = input_block.inner(main[1]);
    frame.render_widget(input_block, main[1]);
    let start = input
        .selected
        .map(|(x, y)| format!("{x},{y}"))
        .unwrap_or_else(|| "click board".to_owned());
    let header = format!("player {player_index}  start {start}  direction: ");
    let h_x = input_inner.x + header.len() as u16;
    let horizontal_button = Rect::new(h_x, input_inner.y, 3, 1);
    let vertical_button = Rect::new(h_x + 4, input_inner.y, 3, 1);
    let mut lines = vec![
        Line::from(vec![
            Span::raw(header),
            Span::styled(" H ", button_style(!input.vertical)),
            Span::raw(" "),
            Span::styled(" V ", button_style(input.vertical)),
        ]),
        Line::from(format!("word: {}", input.text)),
    ];
    lines.push(Line::from(Span::styled(
        input
            .error
            .as_deref()
            .unwrap_or("click a cell, type a word, Enter to play, F5 to pass; blank: [a]"),
        Style::default().fg(input.error.as_ref().map_or(PALETTE[3], |_| PALETTE[8])),
    )));
    if let Some(error) = last_error {
        lines.push(Line::from(Span::styled(
            format!("last error: {error}"),
            Style::default().fg(PALETTE[8]),
        )));
    }
    frame.render_widget(Paragraph::new(lines), input_inner);
    UiAreas {
        board_inner,
        horizontal_button,
        vertical_button,
    }
}

fn draw_board(frame: &mut Frame, board: &Board, area: Rect, selected: Option<(usize, usize)>) {
    let grid_width = board
        .width()
        .saturating_mul(CELL_STEP as usize)
        .saturating_sub(1) as u16;
    let grid_height = board.height() as u16;
    let left = area.x + area.width.saturating_sub(grid_width) / 2;
    let top = area.y + area.height.saturating_sub(grid_height) / 2;
    for y in 0..board.height() {
        let mut spans = Vec::new();
        for x in 0..board.width() {
            let cell = &board[y][x];
            let is_selected = selected == Some((x, y));
            let (label, background, foreground) = match cell.letter {
                Some(letter) => (
                    if cell.tile != cell.letter {
                        format!("{}*", letter as char)
                    } else {
                        format!("{} ", letter.to_ascii_uppercase() as char)
                    },
                    if is_selected { PALETTE[5] } else { PALETTE[4] },
                    Color::Black,
                ),
                None if cell.word_mul > 1 => (
                    format!("{}W", cell.word_mul),
                    if is_selected { PALETTE[5] } else { PALETTE[0] },
                    Color::White,
                ),
                None if cell.letter_mul > 1 => (
                    format!("{}L", cell.letter_mul),
                    if is_selected { PALETTE[5] } else { PALETTE[2] },
                    Color::Black,
                ),
                None => (
                    "  ".to_owned(),
                    if is_selected { PALETTE[5] } else { EMPTY_CELL },
                    Color::White,
                ),
            };
            spans.push(Span::styled(
                label,
                Style::default()
                    .fg(foreground)
                    .bg(background)
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ));
            if x + 1 < board.width() {
                spans.push(Span::raw(" "));
            }
        }
        let row = Paragraph::new(Line::from(spans));
        frame.render_widget(row, Rect::new(left, top + y as u16, grid_width, 1));
    }
}

fn draw_sidebar(
    frame: &mut Frame,
    area: Rect,
    scores: &[u32],
    letter_scores: &[u8; 27],
    hand: &Hand,
    show_hand: bool,
) {
    let rack_lines = usize::from(show_hand) + 1;
    let info_areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length((scores.len() + rack_lines + 2) as u16),
            Constraint::Min(8),
        ])
        .split(area);
    let mut score_lines = Vec::new();
    for (player, score) in scores.iter().enumerate() {
        score_lines.push(Line::from(format!("{player}: {score}")));
    }
    if show_hand {
        score_lines.push(Line::from(format!("rack: {}", hand.to_string())));
    }
    frame.render_widget(
        Paragraph::new(score_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Scores ")
                .border_style(Style::default().fg(PALETTE[5])),
        ),
        info_areas[0],
    );

    let mut value_lines = Vec::new();
    for chunk_start in (0..26).step_by(6) {
        let mut spans = Vec::new();
        for index in chunk_start..(chunk_start + 6).min(26) {
            spans.push(Span::styled(
                format!("{}{} ", (b'a' + index as u8) as char, letter_scores[index]),
                Style::default().fg(PALETTE[(index * 9 / 25).min(9)]),
            ));
        }
        value_lines.push(Line::from(spans));
    }
    value_lines.push(Line::from(Span::styled(
        "?0",
        Style::default().fg(PALETTE[4]),
    )));
    frame.render_widget(
        Paragraph::new(value_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Letter values ")
                .border_style(Style::default().fg(PALETTE[6])),
        ),
        info_areas[1],
    );
}

fn board_position(areas: UiAreas, column: u16, row: u16, board: &Board) -> Option<(usize, usize)> {
    if column < areas.board_inner.x || row < areas.board_inner.y {
        return None;
    }
    let grid_width = board
        .width()
        .saturating_mul(CELL_STEP as usize)
        .saturating_sub(1) as u16;
    let grid_height = board.height() as u16;
    let left = areas.board_inner.x + areas.board_inner.width.saturating_sub(grid_width) / 2;
    let top = areas.board_inner.y + areas.board_inner.height.saturating_sub(grid_height) / 2;
    let dx = column.checked_sub(left)?;
    let dy = row.checked_sub(top)?;
    let x = (dx / CELL_STEP) as usize;
    let y = dy as usize;
    if x < board.width() && y < board.height() && dx % CELL_STEP < CELL_WIDTH {
        Some((x, y))
    } else {
        None
    }
}

fn contains(area: Rect, column: u16, row: u16) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

fn button_style(active: bool) -> Style {
    if active {
        Style::default()
            .fg(Color::Black)
            .bg(PALETTE[3])
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(PALETTE[3])
    }
}

fn parse_word_entry(entry: &str, x: usize, y: usize, vertical: bool) -> Result<Word, String> {
    let mut letters = String::new();
    let mut tiles = String::new();
    let bytes = entry.trim().as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'[' {
            if letters.len() >= 31 {
                return Err("word must contain at most 31 letters".into());
            }
            if index + 2 >= bytes.len()
                || !bytes[index + 1].is_ascii_lowercase()
                || bytes[index + 2] != b']'
            {
                return Err("a blank must be written as [a]".into());
            }
            letters.push(bytes[index + 1] as char);
            tiles.push('?');
            index += 3;
        } else if bytes[index].is_ascii_lowercase() {
            if letters.len() >= 31 {
                return Err("word must contain at most 31 letters".into());
            }
            letters.push(bytes[index] as char);
            tiles.push(bytes[index] as char);
            index += 1;
        } else {
            return Err("enter lowercase letters; mark blank faces as [a]".into());
        }
    }
    if letters.is_empty() || letters.len() > 31 {
        return Err("word must contain 1 to 31 letters".into());
    }
    Word::new(letters, tiles, vertical, y, x).map_err(|error| error.to_string())
}

fn run_draw_ui(
    session: &mut TerminalSession,
    player: usize,
    last_error: &Mutex<Option<String>>,
) -> io::Result<Hand> {
    let mut input = TurnInput::default();
    loop {
        let shown_error = last_error.lock().expect("error state lock").clone();
        session.terminal.draw(|frame| {
            render_draw(frame, player, &input, shown_error.as_deref());
        })?;
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                KeyCode::Esc => {}
                KeyCode::Backspace => {
                    input.text.pop();
                    input.error = None;
                }
                KeyCode::Char(c) if c.is_ascii_lowercase() || c == '?' => {
                    input.text.push(c);
                    input.error = None;
                }
                KeyCode::Enter => match parse_draw_entry(&input.text) {
                    Ok(hand) => {
                        *last_error.lock().expect("error state lock") = None;
                        return Ok(hand);
                    }
                    Err(message) => input.error = Some(message),
                },
                _ => {}
            },
            _ => {}
        }
    }
}

fn render_draw(frame: &mut Frame, player: usize, input: &TurnInput, last_error: Option<&str>) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(format!(" Draw for player {player} "))
        .border_style(Style::default().fg(PALETTE[2]));
    let text = vec![
        Line::from(format!("tiles: {}", input.text)),
        Line::from("enter the physical tiles drawn; use ? for each blank"),
        Line::from(last_error.unwrap_or("press Enter to report the draw")),
    ];
    frame.render_widget(Paragraph::new(text).block(block), frame.area());
}

fn parse_draw_entry(input: &str) -> Result<Hand, String> {
    let bytes = input.trim().as_bytes();
    let mut hand = Hand::default();
    for &tile in bytes {
        match tile {
            b'a'..=b'z' | b'?' => hand.add(tile),
            _ => return Err("draw tiles use lowercase letters and ? for a blank".into()),
        }
    }
    Ok(hand)
}
