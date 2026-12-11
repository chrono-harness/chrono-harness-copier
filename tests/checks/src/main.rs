mod policy;
mod render;
mod update;

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    if let Some(code) = render::timer_mock() {
        return code;
    }
    let mut arguments = env::args_os().skip(1);
    match (arguments.next(), arguments.next(), arguments.next()) {
        (Some(command), Some(stage), None) if command == "render" => {
            match render::check(&PathBuf::from(stage)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            }
        }
        (Some(command), Some(stage), None) if command == "update" => {
            match update::check(&PathBuf::from(stage)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("usage: chrono-copier-checks update STAGE");
            ExitCode::from(2)
        }
    }
}
