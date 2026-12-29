mod context;
mod install;
mod options;
mod output;
mod packages;
mod programs;
mod runner;
mod setup;
mod step;
mod steps;
mod system;
mod tui;

use crate::system::Environment;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = Environment::read();
    let result = match tui::wanted(&args) {
        Some(session) => tui::run(session, env),
        None => runner::run(args, &env),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("error: {err:#}");
            std::process::exit(1);
        }
    }
}
