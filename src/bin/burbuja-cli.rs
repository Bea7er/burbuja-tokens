//! Consola de diagnóstico: totales y, desde fuera, el estado de la ventana.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use burbuja::calendar::{
    FixedOffset, UtcOffset, WindowsLocal, local_day, now_ms, parse_rfc3339_ms,
};
use burbuja::format::format_tokens;
use burbuja::scan::{DataStatus, Ledger, ScanConfig, ScanError, default_root};

const USAGE: &str = "uso: burbuja-cli --version | totals [opciones] | probe [accion] [opciones]";

/// Por qué no se termina con 0.
enum Failure {
    /// Código 2 y la línea de uso.
    Usage,
    /// Código y diagnóstico.
    Exit(u8, String),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", burbuja::version_line("burbuja-cli"));
            Ok(())
        }
        Some("totals") => totals(&args[1..]),
        _ => Err(Failure::Usage),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage) => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        Err(Failure::Exit(code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}

/// Valor de una opción, ya interpretado; ausente o ilegible es uso incorrecto.
fn value<T>(
    args: &mut std::slice::Iter<String>,
    parse: impl Fn(&str) -> Option<T>,
) -> Result<T, Failure> {
    let text = args.next().ok_or(Failure::Usage)?;
    parse(text).ok_or(Failure::Usage)
}

fn folder(text: &str) -> Option<PathBuf> {
    std::path::absolute(text).ok()
}

fn totals(args: &[String]) -> Result<(), Failure> {
    let current = now_ms();
    let (mut now, mut until) = (current, current);
    let mut root = None;
    let mut offset: Box<dyn UtcOffset> = Box::new(WindowsLocal);
    let mut json = false;
    let mut args = args.iter();
    while let Some(name) = args.next() {
        match name.as_str() {
            "--root" => root = Some(value(&mut args, folder)?),
            "--now" => now = value(&mut args, parse_rfc3339_ms)?,
            "--until" => until = value(&mut args, parse_rfc3339_ms)?,
            "--utc-offset-min" => {
                offset = Box::new(FixedOffset(value(&mut args, |text| text.parse().ok())?));
            }
            "--json" => json = true,
            _ => return Err(Failure::Usage),
        }
    }
    let root = root
        .or_else(default_root)
        .ok_or_else(|| Failure::Exit(1, "no se conoce la carpeta de registros".to_owned()))?;

    let mut ledger = Ledger::default();
    let outcome = ledger.refresh(&ScanConfig {
        root: &root,
        now_ms: now,
        until_ms: Some(until),
        offset: offset.as_ref(),
        cancel: &AtomicBool::new(false),
    });
    let status = match outcome {
        Ok(_) => ledger.status(),
        Err(ScanError::RootMissing) => DataStatus::NoData,
        Err(error) => {
            let message = format!("no se pudo leer {}: {error:?}", root.display());
            return Err(Failure::Exit(1, message));
        }
    };
    let report = ledger.totals(status, local_day(now, offset.as_ref()));
    if json {
        let text =
            serde_json::to_string(&report).map_err(|error| Failure::Exit(1, error.to_string()))?;
        println!("{text}");
    } else if status == DataStatus::NoData {
        println!("sin datos");
    } else {
        println!(
            "Hoy {} · 7d {}",
            format_tokens(report.today.headline),
            format_tokens(report.week.headline)
        );
    }
    Ok(())
}
