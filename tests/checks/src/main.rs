mod cases;
mod checkout;
mod policy;
mod render;
mod update;

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    if let Some(status) = render::timer_mock() {
        return status;
    }
    let mut arguments = env::args_os().skip(1);
    let first = arguments.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("check")) {
        let Some(script) = arguments.next() else {
            return ExitCode::from(2);
        };
        return checkout::check(std::path::Path::new(&script), arguments.next().as_deref());
    }
    match (first, arguments.next(), arguments.next()) {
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
