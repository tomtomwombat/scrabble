# scrabble

Scrabble game and interface for implementing scrabble bots.

<img width="856" height="661" alt="scrabble" src="https://github.com/user-attachments/assets/3d3c7200-d439-414e-b26a-1637902ef3d1" />


## Usage
### Play against a simple bot
```
cargo run --release -p client_tui -- --online --players greedy,simple --dictionary words.txt
```
### Play two simple bot against each other
```
cargo run --release -p client_tui -- --online --players simple,simple --dictionary words.txt
```
### Two humans and a simple bot with a physical board
You must enter what each player draws and plays.
```
cargo run --release -p client_tui -- --players human,human,simple --dictionary words.txt
```
### Help
```
cargo run -p client_tui -- --help
```

## Extension
Make a bot of your own by implementing the `Strategy` trait. An example is `SimpleStrategy`.

Register your bot so that it can be started by the client:
```
cargo run --release -p my_client_tui -- --online --players mybot,simple --dictionary ..\scrabble\words.txt
```
Make a new crate, and add the following to main.rs:
```rust
#[derive(Clone, Copy, Debug, Default)]
pub struct Provider;

impl StrategyProvider for Provider {
    fn names(&self) -> &[&str] {
        &["mybot", "simple"]
    }

    fn create(
        &self,
        name: &str,
        context: &StrategyContext,
    ) -> Result<Box<dyn Strategy>, UnknownStrategy> {
        match name {
            "mybot" => Ok(Box::new(MyBot::new())),
            "simple" => Ok(Box::new(game::SimpleStrategy)),
            _ => Err(UnknownStrategy {
                name: name.to_owned(),
            }),
        }
    }
}

fn main() {
    if let Err(error) = client_tui::run_with(&Provider) {
        eprintln!("error: {error}");
        std::process::exit(2);
    }
}
```
