#![windows_subsystem = "windows"]

use std::process::ExitCode;

use burbuja::app::{Options, run};
use burbuja::scan::default_root;
use burbuja::state::default_state_dir;
use burbuja::update::{FEED, UPDATED_ARG};

const DIM_AFTER_SECS: i64 = 600;
/// La burbuja aparece y desaparece con la ventana de este programa.
const FOLLOWED: &str = "claude.exe";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--version") {
        println!("{}", burbuja::version_line("burbuja"));
        return ExitCode::SUCCESS;
    }
    let Some(options) = parse(&args) else {
        eprintln!(
            "uso: burbuja --version | [--hidden] [--root DIR] [--state-dir DIR] \
             [--dim-after-secs N] [--follow EXE] [--updates URL|no] [--updated]"
        );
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
    let (mut hidden, mut follow) = (false, FOLLOWED.to_owned());
    // Una burbuja de prueba, con su propio estado, no busca versiones salvo que se le pida.
    let own_state = args.iter().any(|arg| arg == "--state-dir");
    let mut updates = (!own_state).then(|| FEED.to_owned());
    let mut updated = false;
    let mut args = args.iter();
    while let Some(name) = args.next() {
        if name == "--hidden" {
            hidden = true;
            continue;
        }
        if name == UPDATED_ARG {
            updated = true;
            continue;
        }
        let value = args.next()?;
        match name.as_str() {
            "--root" => root = Some(std::path::absolute(value).ok()?),
            "--state-dir" => state_dir = Some(std::path::absolute(value).ok()?),
            "--updates" => updates = (value != "no").then(|| value.clone()),
            "--follow" => follow.clone_from(value),
            "--dim-after-secs" => dim_after_secs = value.parse().ok().filter(|secs| *secs >= 0)?,
            _ => return None,
        }
    }
    Some(Options {
        root: root?,
        state_dir: state_dir?,
        dim_after_ms: dim_after_secs.checked_mul(1_000)?,
        follow,
        hidden,
        updates,
        updated,
    })
}
