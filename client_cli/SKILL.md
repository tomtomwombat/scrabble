---
name: scrabble-dev
description: Use the Scrabble developer CLI to inspect dictionaries, enumerate moves, and run reproducible games.
---

# Scrabble development workflow

Use `client_cli` for diagnostics and automated experiments. The Ratatui client is the human-facing game client; this CLI intentionally prints full game state.

## Build and test

From the workspace root:

```powershell
cargo check --workspace --all-targets
cargo test --workspace
```

## CLI commands

```powershell
cargo run -p client_cli -- strategies
cargo run -p client_cli -- contains cat zzznotaword
cargo run -p client_cli -- moves --rack aeinrst --limit 25
cargo run -p client_cli -- --seed 42 play --players simple,simple --max-turns 20
```

The default dictionary is `words.txt` in the current working directory. Override it with `--dictionary PATH`. `--seed` sets `fastrand` before rack dealing and play, making runs reproducible.

`moves` enumerates candidate `Word` placements from the empty standard board or from a fixture passed with `--board PATH`. Fixture files contain one row per line: `.` is empty, lowercase letters are regular tiles, uppercase letters are blank tiles showing their assigned letter. All rows must have equal nonzero width. `--rack` accepts lowercase letters and `?` for blanks.

`play --players` accepts a comma-separated list. `human` uses the CLI prompt; other names must be listed by `strategies`. `--max-turns` bounds the run. The CLI prints the full board, each rack, scores, and bag count before each turn and at the end.

The built-in `simple` strategy is `game::SimpleStrategy`. It scans existing board tiles, extends dictionary prefixes with rack tiles, and returns the first legal move it finds. It passes if its search finds no move. The default CLI and Ratatui clients expose it as `simple`.

For the human-facing Ratatui client, run `cargo run -p client_tui -- --players human,simple`. Its default physical mode asks for each rack with draw commands. Use `--online` to let the game deal tiles and show the single human player's rack. With only automated players, it runs without drawing a TUI.

Human prompt commands:

```text
play WORD ROW COL h|v [blank-indexes]
exchange TILES
pass
end
```

Rows, columns, and blank indexes are zero-based. `pass` skips the turn; a full round of consecutive passes ends the game. `end` ends the game immediately.

In the Ratatui client, press F5 to pass and Esc to end the game.

In `client_tui` physical mode, the same bottom input accepts draws such as `draw 0 ab[]`; `[]` means one blank tile. It checks player index, requested tile count, and remaining bag counts.

## Adding a strategy

Built-in strategies belong in the game crate. Client-specific strategies can implement `game::Strategy` in a separate crate and register an explicit command name through a `strategies::StrategyProvider`. Keep command names stable and user-friendly; do not derive them from Rust type paths.

## Useful checks

- Use `contains` to check dictionary loading and normalization.
- Use `moves` with a fixed rack and board fixture to inspect generated `Word`s, coordinates, scores, and blank masks.
- Use `play` with a seed and a small turn limit to reproduce strategy behavior while inspecting all game state.
- If a strategy returns an invalid turn, the CLI stops with an error instead of looping indefinitely.
