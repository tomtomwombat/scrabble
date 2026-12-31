fn main() {
    if let Err(error) = client_tui::run_with(&strategies::SimpleProvider) {
        eprintln!("error: {error}");
        std::process::exit(2);
    }
}
