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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = if tui::wanted(&args) {
        tui::run(args)
    } else {
        runner::run(
            args.into_iter()
                .filter(|arg| arg != tui::PLAIN_FLAG)
                .collect(),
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
