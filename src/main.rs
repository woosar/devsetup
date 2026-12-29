use devsetup::{Environment, run_command_line, run_text_screen, text_screen_session};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = Environment::read();
    let result = match text_screen_session(&args) {
        Some(session) => run_text_screen(session, env),
        None => run_command_line(args, &env),
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("error: {err:#}");
            std::process::exit(1);
        }
    }
}
