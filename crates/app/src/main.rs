use std::process::ExitCode;
use std::time::Instant;

use app::args::{self, Command};

fn main() -> ExitCode {
    let started = Instant::now();
    let command = match args::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Version => println!("orbiterror.com {}", app::VERSION),
        Command::Help => print!("{}", args::usage()),
        Command::Run(config) => {
            env_logger::Builder::from_env(
                env_logger::Env::default().default_filter_or("warn,app=info,renderer=info"),
            )
            .init();
            if let Err(error) = app::app::run(config, started) {
                eprintln!("error: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
