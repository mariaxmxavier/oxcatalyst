use oxcatalyst_hooks::hitl_loop as hitl;
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let Some(path) = env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: hitl-loop <loop.yaml>");
        return ExitCode::from(2);
    };
    let result = hitl::load(&path)
        .and_then(|spec| hitl::run(&spec).map(|_| ()))
        .map_err(|error| {
            eprintln!("{error}");
        });
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
