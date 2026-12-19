use anyhow::{Error, Result, anyhow};

use crate::options::{Action, CliArgs};
use crate::output::OutputTarget;
use crate::runner::refused::Refused;
use crate::runner::{CancelToken, Listing, Outcome, execute, listing};
use crate::system::Environment;

/// The command-line entry: parses `args`, then lists or runs the steps on the console.
pub fn run(args: Vec<String>, env: &Environment) -> Result<i32> {
    let Some(args) = CliArgs::parse(args).map_err(with_hint)? else {
        print!("{}", CliArgs::usage());
        return Ok(0);
    };
    let result = match args.action() {
        Action::List => listing(args, env).map(print_listing),
        Action::Run => {
            execute(args, env, OutputTarget::Console, &CancelToken::new()).map(print_log_path)
        }
    };
    match result {
        Err(err) if err.downcast_ref::<Refused>().is_some() => {
            eprintln!("error: {err:#}");
            Ok(2)
        }
        result => result,
    }
}

fn with_hint(err: Error) -> Error {
    anyhow!("{err:#}\n\nFor the options, run: devsetup --help")
}

fn print_listing(listing: Listing) -> i32 {
    println!("steps on {}:", listing.platform());
    for step in listing.steps() {
        let marker = if step.runs() { "*" } else { " " };
        let track = if step.offers_prerelease() {
            "[pre]"
        } else {
            ""
        };
        println!("  {marker} {:16} {track:5} {}", step.id(), step.label());
    }
    println!("\n(* = runs with the current options, [pre] = offers --prerelease)");
    0
}

fn print_log_path(outcome: Outcome) -> i32 {
    if let Some(log) = outcome.log() {
        println!("  Full log: {}", log.display());
    }
    outcome.code()
}
