#[path = "../frontmatter.rs"]
mod frontmatter;

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let root = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let failures = frontmatter::validate_root(&root);
    if failures.is_empty() {
        println!("All SKILL.md frontmatter parses.");
        return ExitCode::SUCCESS;
    }
    eprintln!("{}", failures.join("\n"));
    eprintln!(
        "\n{} SKILL.md frontmatter error(s). Quote any value containing `: ` or starting with a YAML indicator character.",
        failures.len()
    );
    ExitCode::FAILURE
}
