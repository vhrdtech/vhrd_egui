//! The `ve-release` command, built beside the fake `gh` so the tests can run both.

use std::process::ExitCode;

fn main() -> ExitCode {
    ve_release_cli::main()
}
