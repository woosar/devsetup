mod context;
mod install;
mod options;
mod output;
mod packages;
mod programs;
mod runner;
mod step;
mod steps;
mod system;
mod tui;

use crate::system::Environment;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = Environment::read();
    let result = if tui::wanted(&args) {
        tui::run(args, env)
    } else {
        runner::run(
            args.into_iter()
                .filter(|arg| arg != tui::PLAIN_FLAG)
                .collect(),
            &env,
        )
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("error: {err:#}");
            std::process::exit(1);
        }
    }
}
