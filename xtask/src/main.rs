//! Developer automation: `cargo xtask <task>`.
//!
//! Tasks: `fmt`, `lint`, `test`, `ci` (default).

use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let task = std::env::args().nth(1).unwrap_or_else(|| "ci".to_string());
    let ok = match task.as_str() {
        "fmt" => run("cargo", &["fmt", "--all"]),
        "lint" => lint(),
        "test" => run("cargo", &["test", "--workspace"]),
        "ci" => ci(),
        other => {
            eprintln!("unknown task: {other}");
            eprintln!("available: fmt | lint | test | ci");
            false
        }
    };

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn ci() -> bool {
    run("cargo", &["fmt", "--all", "--check"]) && lint() && run("cargo", &["test", "--workspace"])
}

fn lint() -> bool {
    run(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )
}

fn run(program: &str, args: &[&str]) -> bool {
    println!("xtask: {program} {}", args.join(" "));
    match Command::new(program).args(args).status() {
        Ok(status) => status.success(),
        Err(err) => {
            eprintln!("failed to run {program}: {err}");
            false
        }
    }
}
