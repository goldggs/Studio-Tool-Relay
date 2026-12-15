fn main() {
    eprintln!("Studio Tool Relay: development foundation. Runtime not implemented.");
    #[cfg(not(windows))]
    eprintln!("The application targets Windows. Core tests are portable.");
    std::process::exit(1);
}
