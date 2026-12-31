//! `res-cli` binary entry point: thin wrapper over [`res_cli::run_cli`].

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match res_cli::run_cli(&args) {
        Ok(message) => println!("{message}"),
        Err(error) => {
            eprintln!("res-cli: {error}");
            std::process::exit(1);
        }
    }
}
