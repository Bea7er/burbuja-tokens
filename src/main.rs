#![windows_subsystem = "windows"]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", burbuja::version_line("burbuja"));
            ExitCode::SUCCESS
        }
        None => ExitCode::SUCCESS,
        Some(_) => ExitCode::from(2),
    }
}
