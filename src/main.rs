mod catalog;
mod cli;
mod db;
mod server;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => server::run(),
        _ => std::process::exit(cli::run(&args)),
    }
}
