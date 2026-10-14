fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let store = match arguments.next() {
        None => torment::persistence::FileCampaignStore::from_environment(),
        Some(argument) if argument == "--test-campaign" && arguments.next().is_none() => {
            torment::persistence::FileCampaignStore::for_test_campaign()
        }
        Some(argument) => Err(torment::persistence::SaveError {
            message: format!("Unknown argument: {}", argument.to_string_lossy()),
        }),
    };
    let result = store.and_then(torment::view::run);
    if let Err(error) = result {
        eprintln!("Torment could not start: {error}");
        std::process::exit(1);
    }
}
