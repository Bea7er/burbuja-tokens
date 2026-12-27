//! Versiones nuevas: preguntar a GitHub, descargar, comprobar y sustituir el programa. Es lo
//! único que se conecta por su cuenta. La red la pone el `curl.exe` de Windows, fuera de este
//! proceso, y nada se instala sin que la persona lo pida.

use std::cell::{Cell, RefCell};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

/// Por número y no por nombre: sigue valiendo si la cuenta o el repositorio cambian de nombre, y
/// nadie puede ocupar su sitio quedándose con el nombre antiguo.
pub const FEED: &str = "https://api.github.com/repositories/1509572097/releases/latest";
/// Página que se abre si la actualización falla.
pub const PAGE: &str = "https://github.com/Bea7er/burbuja-tokens/releases/latest";
/// Argumento con el que arranca la versión recién instalada.
pub const UPDATED_ARG: &str = "--updated";

const APP_FILE: &str = "burbuja.exe";
const CLI_FILE: &str = "burbuja-cli.exe";
/// Las pruebas usan un servidor propio en este PC.
const LOCAL_FEED: &str = "http://127.0.0.1:";
const FIRST_CHECK_MS: i64 = 5_000;
const CHECK_MS: i64 = 24 * 3_600_000;
const RETRY_MS: i64 = 3_600_000;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const STACK_BYTES: usize = 256 * 1024;

pub type Version = (u32, u32, u32);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    /// `sha256:` y 64 cifras hexadecimales; lo calcula GitHub.
    pub digest: String,
    #[serde(rename = "browser_download_url")]
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub app: Asset,
    pub cli: Option<Asset>,
}

pub enum News {
    /// La versión nueva, o `None` si esta ya es la última.
    Checked(Option<Release>),
    CheckFailed,
    /// Sustituido y arrancado: esta instancia debe cerrarse.
    Installed,
    InstallFailed,
}

/// `1.2.3`, con o sin `v` delante. Nada más vale.
pub fn parse_version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

pub fn version_text((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

/// Lee la respuesta de GitHub. `None` si no se entiende o le falta el programa.
pub fn parse_release(json: &[u8]) -> Option<Release> {
    #[derive(Deserialize)]
    struct Answer {
        tag_name: String,
        assets: Vec<serde_json::Value>,
    }
    let answer: Answer = serde_json::from_slice(json).ok()?;
    // Uno a uno: un fichero sin huella se ignora, no invalida los demás.
    let assets = answer.assets.into_iter();
    let mut assets: Vec<Asset> = assets
        .filter_map(|asset| serde_json::from_value(asset).ok())
        .collect();
    let mut take = |name: &str| {
        let at = assets.iter().position(|asset| asset.name == name)?;
        Some(assets.swap_remove(at))
    };
    Some(Release {
        version: parse_version(&answer.tag_name)?,
        app: take(APP_FILE)?,
        cli: take(CLI_FILE),
    })
}

/// SHA-256 en hexadecimal.
pub fn sha256(bytes: &[u8]) -> Option<String> {
    let mut hash = [0_u8; 32];
    let length = u32::try_from(bytes.len()).ok()?;
    // SAFETY: ambos búferes son válidos con sus longitudes; sin clave, puntero nulo y 0.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            bytes.as_ptr(),
            length,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    (status == 0).then(|| hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Pone `new` en el sitio de `target`, que puede estar en uso: Windows deja renombrarlo.
pub fn swap(target: &Path, new: &Path) -> io::Result<()> {
    let old = beside(target, "anterior");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(target, &old)?;
    std::fs::rename(new, target).inspect_err(|_| {
        let _ = std::fs::rename(&old, target);
    })
}

/// `burbuja.exe` → `burbuja-nueva.exe`, en la misma carpeta.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}-{suffix}.exe"))
}

/// Hace el trabajo en hilos que solo existen mientras dura; el resultado se recoge con `news`.
pub struct Updater {
    /// `None`: no se buscan versiones.
    feed: Option<String>,
    next_check: Cell<i64>,
    busy: Cell<bool>,
    offer: RefCell<Option<Release>>,
    shared: Arc<Mutex<Option<News>>>,
}

impl Updater {
    pub fn new(feed: Option<String>, now_ms: i64) -> Updater {
        Updater {
            feed,
            next_check: Cell::new(now_ms + FIRST_CHECK_MS),
            busy: Cell::default(),
            offer: RefCell::default(),
            shared: Arc::default(),
        }
    }

    /// La versión que se puede instalar ahora mismo.
    pub fn offered(&self) -> Option<Version> {
        let offer = self.offer.borrow();
        offer
            .as_ref()
            .filter(|_| !self.busy.get())
            .map(|release| release.version)
    }

    /// Pregunta si ya toca. Se mira la hora real: suspender el PC no retrasa la cuenta.
    pub fn tick(&self, now_ms: i64, notify: impl FnOnce() + Send + 'static) {
        let wait = self.next_check.get() - now_ms;
        // Más de un día por delante: alguien atrasó el reloj.
        if self.busy.get() || (1..=CHECK_MS).contains(&wait) {
            return;
        }
        let Some(feed) = self.feed.clone() else {
            return;
        };
        self.next_check.set(now_ms + CHECK_MS);
        self.start(notify, move || {
            tidy();
            match check(&feed) {
                Some(release) => News::Checked(is_newer(&release).then_some(release)),
                None => News::CheckFailed,
            }
        });
    }

    /// Descarga e instala lo ofrecido. Sin oferta, o ya en ello, no hace nada.
    pub fn install(&self, notify: impl FnOnce() + Send + 'static) {
        let offer = self.offer.borrow().clone();
        if let (Some(release), false) = (offer, self.busy.get()) {
            self.start(notify, move || match install(&release) {
                Some(()) => News::Installed,
                None => News::InstallFailed,
            });
        }
    }

    /// Lo que dejó el último trabajo.
    pub fn news(&self, now_ms: i64) -> Option<News> {
        let news = {
            let mut slot = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            slot.take()
        }?;
        self.busy.set(false);
        match &news {
            News::Checked(release) => {
                self.offer.replace(release.clone());
            }
            News::CheckFailed => self.next_check.set(now_ms + RETRY_MS),
            News::Installed | News::InstallFailed => {}
        }
        Some(news)
    }

    fn start(
        &self,
        notify: impl FnOnce() + Send + 'static,
        work: impl FnOnce() -> News + Send + 'static,
    ) {
        let shared = Arc::clone(&self.shared);
        let thread = std::thread::Builder::new()
            .name("burbuja-version".to_owned())
            .stack_size(STACK_BYTES)
            .spawn(move || {
                let news = work();
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = Some(news);
                notify();
            });
        self.busy.set(thread.is_ok());
    }
}

fn is_newer(release: &Release) -> bool {
    parse_version(crate::VERSION).is_some_and(|current| release.version > current)
}

fn check(feed: &str) -> Option<Release> {
    let output = curl(feed).stdout(Stdio::piped()).output().ok()?;
    output.status.success().then_some(())?;
    parse_release(&output.stdout)
}

fn install(release: &Release) -> Option<()> {
    let exe = std::env::current_exe().ok()?;
    let new = beside(&exe, "nueva");
    let ready = download(&release.app, &new).filter(|()| answers(&new, release.version));
    if ready.is_none() {
        let _ = std::fs::remove_file(&new);
        return None;
    }
    // La herramienta de consola es secundaria: si falla, se queda la que hay.
    let cli = exe.with_file_name(CLI_FILE);
    if let Some(asset) = release.cli.as_ref().filter(|_| cli.exists()) {
        let new = beside(&cli, "nueva");
        if download(asset, &new)
            .and_then(|()| swap(&cli, &new).ok())
            .is_none()
        {
            let _ = std::fs::remove_file(&new);
        }
    }
    swap(&exe, &new).ok()?;
    let arguments = std::env::args_os().skip(1);
    let started = Command::new(&exe)
        .args(arguments.filter(|argument| argument != UPDATED_ARG))
        .arg(UPDATED_ARG)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if started.is_err() {
        let _ = std::fs::rename(&exe, &new);
        let _ = std::fs::rename(beside(&exe, "anterior"), &exe);
    }
    started.ok().map(drop)
}

/// Descarga y comprueba tamaño y huella.
fn download(asset: &Asset, to: &Path) -> Option<()> {
    let status = curl(&asset.url).arg("--output").arg(to).status().ok()?;
    status.success().then_some(())?;
    let bytes = std::fs::read(to).ok()?;
    let expected = asset.digest.strip_prefix("sha256:")?;
    let same = bytes.len() as u64 == asset.size && sha256(&bytes)?.eq_ignore_ascii_case(expected);
    same.then_some(())
}

/// El programa descargado arranca en este PC y dice ser la versión anunciada.
fn answers(program: &Path, version: Version) -> bool {
    let output = Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let expected = format!("burbuja {}", version_text(version));
    output.is_ok_and(|output| output.stdout.trim_ascii() == expected.as_bytes())
}

/// Borra lo que dejó una actualización anterior.
fn tidy() {
    if let Ok(exe) = std::env::current_exe() {
        for file in [exe.with_file_name(CLI_FILE), exe] {
            for suffix in ["nueva", "anterior"] {
                let _ = std::fs::remove_file(beside(&file, suffix));
            }
        }
    }
}

/// Solo HTTPS, también tras una redirección. No manda ningún dato aparte de la petición.
fn curl(url: &str) -> Command {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut command = Command::new(PathBuf::from(windows).join("System32\\curl.exe"));
    let protocol = if url.starts_with(LOCAL_FEED) {
        "=http"
    } else {
        "=https"
    };
    command
        .arg("--disable") // sin la configuración personal de curl
        .args(["--silent", "--fail", "--location", "--globoff"])
        .args(["--proto", protocol, "--proto-redir", protocol])
        .args(["--connect-timeout", "20", "--max-time", "300"])
        .args(["--max-filesize", &MAX_BYTES.to_string()])
        .args(["--user-agent", "burbuja-de-tokens"])
        .args(["--url", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}
