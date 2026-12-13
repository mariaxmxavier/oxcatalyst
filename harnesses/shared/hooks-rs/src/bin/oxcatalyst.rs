#[path = "../crew.rs"]
mod crew;
#[path = "../herdr_crew.rs"]
mod herdr_crew;
#[path = "../herdr.rs"]
mod herdr;
#[path = "../installer.rs"]
mod installer;

use installer::{Action, Layout};
use std::{
    env, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let root = env::var_os("OXCATALYST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."));
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if args.first().is_some_and(|arg| arg == "crew") {
        return run_crew(&args[1..], &root, &home);
    }
    if args.first().is_some_and(|arg| arg == "__replace-pending") {
        if args.len() != 3 {
            eprintln!("invalid internal replacement arguments");
            return ExitCode::from(2);
        }
        return match installer::replace_pending(&PathBuf::from(&args[1]), &PathBuf::from(&args[2]))
        {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("installer replacement failed: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let options = match installer::parse_args(&args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    if options.action == Action::Help {
        println!(
            "oxcatalyst install|sync|uninstall|status|update [--force] [--verbose] [--dry-run]\noxcatalyst crew flags <role> --agent <claude|codex> [--config <path>]\noxcatalyst crew track [--clone <path>]\noxcatalyst crew clone-dir"
        );
        return ExitCode::SUCCESS;
    }
    let codex = env::var_os("CODEX_HOME").map(PathBuf::from);
    let layout = Layout::new(root.clone(), home.clone(), codex);
    let result = match options.action {
        Action::Sync => installer::sync(&layout, options.flags.force, options.flags.dry_run),
        Action::Uninstall => installer::uninstall(&layout, options.flags.dry_run),
        Action::Status => installer::status(&layout),
        Action::Install => installer::install(&layout, options.flags),
        Action::Update => {
            // The research clone comes first: if it cannot be located, nothing is changed yet.
            research_clone(&home).and_then(|clone| {
                let mut lines = installer::update_upstream(&layout, options.flags.verbose)?;
                lines.extend(herdr_crew::refresh(&root, &clone)?);
                Ok(lines)
            })
        }
        Action::Help => unreachable!(),
    };
    match result {
        Ok(lines) => {
            for line in &lines {
                if options.flags.verbose
                    || options.flags.dry_run
                    || line.starts_with("skip ")
                    || line.starts_with("herdr    restart ")
                    || line.starts_with("warning:")
                    || line.starts_with("tier ")
                    || line == "in sync"
                    || options.action == Action::Status
                {
                    println!(
                        "{}{}",
                        if options.flags.dry_run {
                            "[dry-run] "
                        } else {
                            ""
                        },
                        line
                    );
                }
            }
            if options.action == Action::Status {
                if lines.is_empty() {
                    println!("in sync");
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn research_clone(home: &Path) -> io::Result<PathBuf> {
    let path = env::var_os("PATH");
    herdr_crew::clone_dir(home, env::var_os(herdr_crew::CLONE_ENV), path.as_deref())
}

/// Runs `oxcatalyst crew ...`: flag resolution, upstream tracking and the clone location.
fn run_crew(args: &[String], root: &Path, home: &Path) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("track") => {
            let clone = match parse_clone_option(&args[1..]) {
                Ok(Some(path)) => Ok(path),
                Ok(None) => research_clone(home),
                Err(error) => Err(error),
            };
            let result = clone
                .and_then(|clone| herdr_crew::track(&clone, &root.join(herdr_crew::SNAPSHOT_PATH)));
            match result {
                Ok(lines) => {
                    for line in lines {
                        println!("{line}");
                    }
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("crew track failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("clone-dir") => match research_clone(home) {
            Ok(path) => {
                println!("{}", path.display());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        _ => match crew::run(args, &root.join(herdr_crew::SNAPSHOT_PATH)) {
            Ok(line) => {
                println!("{line}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        },
    }
}

fn parse_clone_option(args: &[String]) -> io::Result<Option<PathBuf>> {
    match args {
        [] => Ok(None),
        [flag, path] if flag == "--clone" => Ok(Some(PathBuf::from(path))),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: oxcatalyst crew track [--clone <path>]",
        )),
    }
}
