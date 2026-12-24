#![windows_subsystem = "windows"]

use std::process::ExitCode;

use burbuja::app::{Options, run};
use burbuja::scan::default_root;
use burbuja::state::default_state_dir;

const DIM_AFTER_SECS: i64 = 600;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--version") {
        println!("{}", burbuja::version_line("burbuja"));
        return ExitCode::SUCCESS;
    }
    let Some(options) = parse(&args) else {
        eprintln!("uso: burbuja --version | [--root DIR] [--state-dir DIR] [--dim-after-secs N]");
        return ExitCode::from(2);
    };
    match run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[String]) -> Option<Options> {
    let (mut root, mut state_dir) = (default_root(), default_state_dir());
    let mut dim_after_secs = DIM_AFTER_SECS;
    let mut args = args.iter();
    while let Some(name) = args.next() {
        let value = args.next()?;
        match name.as_str() {
            "--root" => root = Some(std::path::absolute(value).ok()?),
            "--state-dir" => state_dir = Some(std::path::absolute(value).ok()?),
            "--dim-after-secs" => dim_after_secs = value.parse().ok().filter(|secs| *secs >= 0)?,
            _ => return None,
        }
    }
    Some(Options {
        root: root?,
        state_dir: state_dir?,
        dim_after_ms: dim_after_secs.checked_mul(1_000)?,
    })
}
