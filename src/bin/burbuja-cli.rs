use std::process::ExitCode;

const USAGE: &str = "uso: burbuja-cli --version | totals [opciones] | probe [accion] [opciones]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", burbuja::version_line("burbuja-cli"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
