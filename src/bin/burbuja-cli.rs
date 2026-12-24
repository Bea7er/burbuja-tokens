//! Consola de diagnóstico: totales y, desde fuera, el estado de la ventana.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use burbuja::calendar::{
    FixedOffset, UtcOffset, WindowsLocal, local_day, now_ms, parse_rfc3339_ms,
};
use burbuja::format::format_tokens;
use burbuja::ipc::{self, ProbeError, ProbeReport};
use burbuja::scan::{DataStatus, Ledger, ScanConfig, ScanError, default_root};
use burbuja::state::default_state_dir;
use serde_json::Value;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, WM_CLOSE, WM_DISPLAYCHANGE,
};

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
        Some("probe") => parse_probe(&args[1..]).and_then(|options| probe(&options)),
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

const RETRY: Duration = Duration::from_millis(100);

enum Action {
    /// Solo consulta.
    Query,
    /// Comando de `ipc` y su dato.
    Command(usize, isize),
    /// Mensaje real de Windows, para probar el manejador auténtico.
    Message(u32),
    Quit,
    Cpu,
}

enum Test {
    Equal(String),
    Below(i64),
    Above(i64),
}

struct ProbeOptions {
    action: Action,
    state_dir: PathBuf,
    wait: Duration,
    if_running: bool,
    seconds: u64,
    /// Ruta con puntos dentro del informe y lo que debe cumplir.
    expected: Vec<(String, Test)>,
}

fn parse_probe(args: &[String]) -> Result<ProbeOptions, Failure> {
    let mut args = args.iter();
    let coordinate = |text: &str| text.parse::<i32>().ok();
    let named = args.as_slice().first().filter(|arg| !arg.starts_with("--"));
    let action = match named.map(String::as_str) {
        None => Action::Query,
        Some(name) => {
            args.next();
            match name {
                "show" => Action::Command(ipc::SHOW, 0),
                "hide" => Action::Command(ipc::HIDE, 0),
                "hover-on" => Action::Command(ipc::HOVER_ON, 0),
                "hover-off" => Action::Command(ipc::HOVER_OFF, 0),
                "drag" => {
                    let x = value(&mut args, coordinate)?;
                    let y = value(&mut args, coordinate)?;
                    Action::Command(ipc::DRAG, ipc::pack_point(x, y))
                }
                "close" => Action::Message(WM_CLOSE),
                "display-change" => Action::Message(WM_DISPLAYCHANGE),
                "taskbar-created" => Action::Message(ipc::registered_message("TaskbarCreated")),
                "quit" => Action::Quit,
                "cpu" => Action::Cpu,
                _ => return Err(Failure::Usage),
            }
        }
    };
    let mut state_dir = default_state_dir();
    let mut options = ProbeOptions {
        action,
        state_dir: PathBuf::new(),
        wait: Duration::from_millis(5_000),
        if_running: false,
        seconds: 60,
        expected: Vec::new(),
    };
    let pair = |text: &str| {
        let (key, wanted) = text.split_once('=')?;
        Some((key.to_owned(), wanted.to_owned()))
    };
    let limit = |text: &str| pair(text).and_then(|(key, n)| Some((key, n.parse::<i64>().ok()?)));
    while let Some(name) = args.next() {
        match name.as_str() {
            "--state-dir" => state_dir = Some(value(&mut args, folder)?),
            "--wait-ms" => {
                options.wait = Duration::from_millis(value(&mut args, |text| text.parse().ok())?);
            }
            "--if-running" if matches!(options.action, Action::Quit) => options.if_running = true,
            "--seconds" => options.seconds = value(&mut args, |text| text.parse().ok())?,
            "--expect" => {
                let (key, wanted) = value(&mut args, pair)?;
                options.expected.push((key, Test::Equal(wanted)));
            }
            "--expect-lt" => {
                let (key, bound) = value(&mut args, limit)?;
                options.expected.push((key, Test::Below(bound)));
            }
            "--expect-gt" => {
                let (key, bound) = value(&mut args, limit)?;
                options.expected.push((key, Test::Above(bound)));
            }
            _ => return Err(Failure::Usage),
        }
    }
    options.state_dir = state_dir
        .ok_or_else(|| Failure::Exit(1, "no se conoce la carpeta de estado".to_owned()))?;
    Ok(options)
}

fn answer<T>(result: Result<T, ProbeError>) -> Result<T, Failure> {
    result.map_err(|error| match error {
        ProbeError::NoAnswer => Failure::Exit(4, "la ventana no respondió".to_owned()),
        ProbeError::Failed(message) => Failure::Exit(1, message),
    })
}

fn probe(options: &ProbeOptions) -> Result<(), Failure> {
    // SAFETY: sin punteros; sin esto Windows daría coordenadas virtualizadas.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let start = Instant::now();
    let id = ipc::instance_id(&options.state_dir);
    let hwnd = loop {
        if let Some(hwnd) = ipc::find_window(&id) {
            break hwnd;
        }
        if options.if_running {
            return Ok(());
        }
        if start.elapsed() >= options.wait {
            return Err(Failure::Exit(
                3,
                "no hay ninguna burbuja abierta".to_owned(),
            ));
        }
        std::thread::sleep(RETRY);
    };
    let collect = || answer(ipc::collect_report(hwnd, &options.state_dir));
    let mut cpu_delta_ms = 0;
    match options.action {
        Action::Query => {}
        Action::Command(command, data) => answer(ipc::command(hwnd, command, data))?,
        Action::Message(message) => {
            let sent = ipc::send(hwnd, message, 0, 0).ok_or(ProbeError::NoAnswer);
            answer(sent)?;
        }
        Action::Quit => return quit(hwnd, options.wait),
        Action::Cpu => {
            let before = collect()?.cpu_ms;
            std::thread::sleep(Duration::from_secs(options.seconds));
            cpu_delta_ms = collect()?.cpu_ms.saturating_sub(before);
        }
    }
    loop {
        let report = ProbeReport {
            cpu_delta_ms,
            ..collect()?
        };
        let json = serde_json::to_value(&report);
        let json = json.map_err(|error| Failure::Exit(1, error.to_string()))?;
        let unmet = unmet(&json, &options.expected)?;
        if unmet.is_none() || start.elapsed() >= options.wait {
            let text = serde_json::to_string(&report);
            println!("{}", text.unwrap_or_default());
            return unmet.map_or(Ok(()), |message| Err(Failure::Exit(5, message)));
        }
        std::thread::sleep(RETRY);
    }
}

/// Primera expectativa que no se cumple. Una clave inexistente es uso incorrecto.
fn unmet(report: &Value, expected: &[(String, Test)]) -> Result<Option<String>, Failure> {
    for (key, test) in expected {
        let found = key
            .split('.')
            .try_fold(report, |value, part| value.get(part));
        let found = found.ok_or(Failure::Usage)?;
        let number = || found.as_i64().ok_or(Failure::Usage);
        let met = match test {
            Test::Equal(wanted) => {
                let text = found.as_str().map(str::to_owned);
                *wanted == text.unwrap_or_else(|| found.to_string())
            }
            Test::Below(bound) => number()? < *bound,
            Test::Above(bound) => number()? > *bound,
        };
        if !met {
            return Ok(Some(format!("no se cumple {key}: vale {found}")));
        }
    }
    Ok(None)
}

/// Pide el cierre y espera a que el proceso termine.
fn quit(hwnd: HWND, wait: Duration) -> Result<(), Failure> {
    let mut pid = 0;
    // SAFETY: `pid` es local; el proceso se abre antes de pedirle que termine.
    let process = unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        OpenProcess(PROCESS_SYNCHRONIZE, 0, pid)
    };
    if process.is_null() {
        let error = std::io::Error::last_os_error();
        return Err(Failure::Exit(1, format!("OpenProcess: {error}")));
    }
    let sent = answer(ipc::command(hwnd, ipc::QUIT, 0));
    let limit = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: el manejador es nuestro y se cierra una sola vez.
    let ended = unsafe {
        let ended = sent.is_ok() && WaitForSingleObject(process, limit) == WAIT_OBJECT_0;
        CloseHandle(process);
        ended
    };
    sent?;
    if ended {
        Ok(())
    } else {
        Err(Failure::Exit(
            4,
            "el proceso no terminó a tiempo".to_owned(),
        ))
    }
}
