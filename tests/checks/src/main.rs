mod cases;
mod checkout;
mod compatible;
mod diagnostics;
mod policy;
mod release_tests;
mod render;
mod update;

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    if let Some(code) = diagnostics::mock() {
        return code;
    }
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
    if first.as_deref() == Some(std::ffi::OsStr::new("release-cases")) {
        print!("{}", release_tests::CASES);
        return ExitCode::SUCCESS;
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("compatible-case")) {
        let name = arguments
            .next()
            .and_then(|arg| arg.into_string().ok())
            .unwrap_or_default();
        return match compatible::run(&name) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("release-case")) {
        let name = arguments
            .next()
            .and_then(|arg| arg.into_string().ok())
            .unwrap_or_default();
        return match release_tests::run(&name) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let paths: Vec<_> = arguments.map(PathBuf::from).collect();
    let result = match (
        first.as_deref().and_then(std::ffi::OsStr::to_str),
        paths.as_slice(),
    ) {
        (Some("check_render.py"), paths) => render::check_paths(paths),
        (Some("check_update.py"), [stage, ..]) => update::check(stage),
        (Some("check_update.py"), []) => Err("update expects a staging directory".into()),
        (Some("render"), [stage]) => render::check(stage),
        (Some("update"), [stage]) => update::check(stage),
        _ => {
            eprintln!("usage: chrono-copier-checks update STAGE");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
