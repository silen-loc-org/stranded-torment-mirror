fn main() {
    if let Err(error) = torment::view::run() {
        eprintln!("Torment could not start: {error}");
        std::process::exit(1);
    }
}
