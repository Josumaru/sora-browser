//! Developer automation: `cargo xtask <task>`.
//!
//! Tasks: `fmt`, `lint`, `test`, `ci` (default), `install-hooks`.

use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let task = std::env::args().nth(1).unwrap_or_else(|| "ci".to_string());
    let ok = match task.as_str() {
        "fmt" => run("cargo", &["fmt", "--all"]),
        "lint" => lint(),
        "test" => run("cargo", &["test", "--workspace"]),
        "ci" => ci(),
        "install-hooks" => install_hooks(),
        other => {
            eprintln!("unknown task: {other}");
            eprintln!("available: fmt | lint | test | ci | install-hooks");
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

/// Points git at the committed `.githooks` directory and marks hooks executable.
fn install_hooks() -> bool {
    if !run("git", &["config", "core.hooksPath", ".githooks"]) {
        return false;
    }

    #[cfg(unix)]
    {
        if let Err(err) = make_executable(".githooks/pre-commit") {
            eprintln!("failed to chmod .githooks/pre-commit: {err}");
            return false;
        }
    }

    println!("xtask: git hooks installed (core.hooksPath = .githooks)");
    true
}

#[cfg(unix)]
fn make_executable(path: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions)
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
