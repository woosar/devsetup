mod data_structures;
mod helpers;
mod tui;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = if tui::wanted(&args) {
        tui::run(args)
    } else {
        helpers::run(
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
