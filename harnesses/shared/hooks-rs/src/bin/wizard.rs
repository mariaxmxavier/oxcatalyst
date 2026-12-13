#[path = "../wizard.rs"]
mod wizard;
use std::{env, path::PathBuf, process::ExitCode};
fn main() -> ExitCode {
    let Some(path) = env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: oxcatalyst-wizard <wizard.yaml>");
        return ExitCode::from(2);
    };
    match wizard::load(&path).and_then(|spec| wizard::run(&spec)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
