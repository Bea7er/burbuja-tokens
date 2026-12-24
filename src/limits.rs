//! Porcentaje usado del plan. Lo da el propio Claude Code con `claude -p /usage`, que no gasta
//! tokens: aquí no se tocan credenciales ni red, solo se lee el texto que imprime.

use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

/// Entre dos consultas con actividad en los registros.
const ACTIVE: Duration = Duration::from_secs(60);
/// Sin actividad: basta para ver reinicios y lo gastado en otros sitios.
const QUIET: Duration = Duration::from_secs(300);
/// Tras un fallo o un texto que no se entiende.
const FAILED: Duration = Duration::from_secs(600);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(100);
const STACK_BYTES: usize = 256 * 1024;

/// Porcentajes usados, 0..=100.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Ventana de 5 horas.
    pub session: u8,
    /// Semana, todos los modelos.
    pub week: u8,
}

/// `None` si falta alguno de los dos: mejor anillos vacíos que una cifra dudosa.
pub fn parse_usage(text: &str) -> Option<Limits> {
    let percent = |label: &str| {
        let line = text
            .lines()
            .find_map(|line| line.trim().strip_prefix(label))?;
        let number = line.split_once("% used")?.0.trim();
        let whole = number.split('.').next()?;
        whole.parse::<u8>().ok().filter(|value| *value <= 100)
    };
    Some(Limits {
        session: percent("Current session:")?,
        week: percent("Current week (all models):")?,
    })
}

enum Message {
    Activity,
    Stop,
}

/// Hilo que consulta los límites. Al soltarlo termina, también a mitad de una consulta.
pub struct LimitsWatch {
    sender: Sender<Message>,
    latest: Arc<Mutex<Option<Limits>>>,
    thread: Option<JoinHandle<()>>,
}

impl LimitsWatch {
    /// `notify` se llama desde el hilo cuando cambia el valor.
    pub fn start(folder: PathBuf, notify: Box<dyn Fn() + Send>) -> io::Result<LimitsWatch> {
        let (sender, receiver) = channel();
        let latest = Arc::new(Mutex::new(None));
        let shared = Arc::clone(&latest);
        let thread = std::thread::Builder::new()
            .name("burbuja-limites".to_owned())
            .stack_size(STACK_BYTES)
            .spawn(move || run(&folder, &receiver, &shared, &notify))?;
        Ok(LimitsWatch {
            sender,
            latest,
            thread: Some(thread),
        })
    }

    /// Hubo consumo: la próxima consulta se adelanta.
    pub fn activity(&self) {
        let _ = self.sender.send(Message::Activity);
    }

    pub fn latest(&self) -> Option<Limits> {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for LimitsWatch {
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    folder: &PathBuf,
    receiver: &Receiver<Message>,
    latest: &Mutex<Option<Limits>>,
    notify: &(dyn Fn() + Send),
) {
    loop {
        let Ok((answer, mut active)) = ask(folder, receiver) else {
            return;
        };
        // Un fallo borra el valor: un porcentaje viejo parecería actual.
        let limits = answer.as_deref().and_then(parse_usage);
        let previous = {
            let mut slot = latest.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::replace(&mut *slot, limits)
        };
        if previous != limits {
            notify();
        }
        let asked = Instant::now();
        loop {
            let period = match (limits, active) {
                (None, _) => FAILED,
                (Some(_), true) => ACTIVE,
                (Some(_), false) => QUIET,
            };
            match receiver.recv_timeout(period.saturating_sub(asked.elapsed())) {
                Ok(Message::Activity) => active = true,
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
    }
}

struct Stopped;

/// Texto de `/usage`, o `None` si falló, y si hubo actividad mientras tanto.
fn ask(folder: &PathBuf, receiver: &Receiver<Message>) -> Result<(Option<String>, bool), Stopped> {
    let mut command = Command::new(program());
    command
        .args(["-p", "/usage", "--output-format", "text"])
        // Sin sesión en disco, ganchos, extensiones ni herramientas: solo la consulta.
        .args([
            "--no-session-persistence",
            "--safe-mode",
            "--strict-mcp-config",
        ])
        .args(["--max-turns", "1", "--tools", ""])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    let Ok(mut child) = command.spawn() else {
        return Ok((None, false));
    };
    let started = Instant::now();
    let mut active = false;
    // La respuesta ocupa unos 2 KB y cabe en la tubería: se puede leer al terminar.
    let finished = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if started.elapsed() < ANSWER_TIMEOUT => {}
            _ => break false,
        }
        match receiver.recv_timeout(POLL) {
            Ok(Message::Activity) => active = true,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Stopped);
            }
        }
    };
    if !finished {
        let _ = child.kill();
        let _ = child.wait();
        return Ok((None, active));
    }
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .map(|mut out| out.read_to_end(&mut bytes));
    let answer = matches!(read, Some(Ok(_)));
    Ok((
        answer.then(|| String::from_utf8_lossy(&bytes).into_owned()),
        active,
    ))
}

/// La instalación habitual de Claude Code o, si no está, la del PATH.
fn program() -> PathBuf {
    let usual = std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join(".local\\bin\\claude.exe"));
    usual
        .filter(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from("claude"))
}
