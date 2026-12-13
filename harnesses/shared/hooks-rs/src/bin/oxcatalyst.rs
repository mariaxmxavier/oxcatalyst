#[path = "../crew.rs"]
mod crew;
#[path = "../herdr.rs"]
mod herdr;
#[path = "../installer.rs"]
mod installer;

use installer::{Action, Layout};
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "crew") {
        return match crew::run(&args[1..]) {
            Ok(line) => {
                println!("{line}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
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
            "oxcatalyst install|sync|uninstall|status|update [--force] [--verbose] [--dry-run]\noxcatalyst crew flags <role> --agent <claude|codex> [--config <path>]"
        );
        return ExitCode::SUCCESS;
    }
    let root = env::var_os("OXCATALYST_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."));
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let codex = env::var_os("CODEX_HOME").map(PathBuf::from);
    let layout = Layout::new(root, home, codex);
    let result = match options.action {
        Action::Sync => installer::sync(&layout, options.flags.force, options.flags.dry_run),
        Action::Uninstall => installer::uninstall(&layout, options.flags.dry_run),
        Action::Status => installer::status(&layout),
        Action::Install => installer::install(&layout, options.flags),
        Action::Update => installer::update_upstream(&layout, options.flags.verbose),
        Action::Help => unreachable!(),
    };
    match result {
        Ok(lines) => {
            for line in &lines {
                if options.flags.verbose
                    || options.flags.dry_run
                    || line.starts_with("skip ")
                    || line.starts_with("herdr    restart ")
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
