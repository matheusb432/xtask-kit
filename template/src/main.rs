fn main() {
    if let Err(error) = xtask::run() {
        eprintln!("Error: {error:#}");
        std::process::exit(1);
    }
}
