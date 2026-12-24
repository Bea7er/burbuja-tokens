//! Hilo de datos: único que lee los registros y único que escribe `state.json`.

use std::io;
use std::path::PathBuf;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};

use crate::calendar::{LocalDay, UtcOffset, local_day, next_local_midnight_ms, timezone_key};
use crate::scan::{DataStatus, Ledger, ScanConfig, ScanError};
use crate::state::{Position, State, save};
use crate::usage::Counts;
use crate::watch::DirWatcher;

const STACK_BYTES: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub status: DataStatus,
    pub today: Counts,
    pub week: Counts,
    pub activity_ms: Option<i64>,
    /// Sin actividad durante `dim_after_ms`.
    pub idle: bool,
    /// Duración de la primera lectura.
    pub scan_ms: u64,
}

pub enum WorkerMsg {
    Position(Position),
    Stop,
}

pub struct WorkerConfig {
    pub root: PathBuf,
    pub state_dir: PathBuf,
    pub dim_after_ms: i64,
    pub refresh_min_ms: u64,
    pub rescan_ms: u64,
    pub save_ms: u64,
    pub timezone_key: String,
    pub offset: Box<dyn UtcOffset + Send>,
    pub clock: Box<dyn Fn() -> i64 + Send>,
}

struct Shared {
    inbox: Mutex<Vec<WorkerMsg>>,
    latest: Mutex<Option<Summary>>,
    cancel: AtomicBool,
    /// HANDLE de un evento de reinicio automático.
    wake: isize,
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: el evento es nuestro y ya no queda ningún hilo que lo use.
        unsafe { CloseHandle(self.wake as HANDLE) };
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Worker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// `notify` se llama desde el hilo de datos cada vez que cambia el resumen.
    pub fn start(
        config: WorkerConfig,
        saved: Option<State>,
        notify: Box<dyn Fn() + Send>,
    ) -> io::Result<Worker> {
        // SAFETY: sin nombre ni atributos; se comprueba el resultado.
        let wake = unsafe { CreateEventW(null(), 0, 0, null()) };
        if wake.is_null() {
            return Err(io::Error::last_os_error());
        }
        let shared = Arc::new(Shared {
            inbox: Mutex::default(),
            latest: Mutex::default(),
            cancel: AtomicBool::new(false),
            wake: wake as isize,
        });
        let mut job = Job::new(config, saved, notify, Arc::clone(&shared));
        let thread = std::thread::Builder::new()
            .name("burbuja-datos".to_owned())
            .stack_size(STACK_BYTES)
            .spawn(move || job.run())?;
        Ok(Worker {
            shared,
            thread: Some(thread),
        })
    }

    pub fn send(&self, message: WorkerMsg) {
        lock(&self.shared.inbox).push(message);
        // SAFETY: el evento vive tanto como `shared`.
        unsafe { SetEvent(self.shared.wake as HANDLE) };
    }

    /// Copia del último resumen.
    pub fn latest(&self) -> Option<Summary> {
        *lock(&self.shared.latest)
    }

    /// Interrumpe la lectura en curso, guarda y espera al hilo. Repetible.
    pub fn stop(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.shared.cancel.store(true, Ordering::Relaxed);
            self.send(WorkerMsg::Stop);
            let _ = thread.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Todo lo que posee el hilo.
struct Job {
    config: WorkerConfig,
    notify: Box<dyn Fn() + Send>,
    shared: Arc<Shared>,
    root: String,
    ledger: Ledger,
    position: Option<Position>,
    watcher: Option<DirWatcherOnThread>,
    status: DataStatus,
    scan_ms: Option<u64>,
    /// Hay algo sin guardar.
    dirty: bool,
    /// El vigilante avisó y aún no se ha refrescado.
    pending: bool,
    refreshed_day: LocalDay,
    refreshed_at: Instant,
    saved_at: Instant,
}

/// El vigilante se abre, se usa y se cierra dentro del hilo de datos.
struct DirWatcherOnThread(DirWatcher);

// SAFETY: `Job` se mueve al hilo con `watcher` a `None`; el vigilante nace y muere allí.
unsafe impl Send for DirWatcherOnThread {}

impl Job {
    fn new(
        config: WorkerConfig,
        saved: Option<State>,
        notify: Box<dyn Fn() + Send>,
        shared: Arc<Shared>,
    ) -> Job {
        let root = config.root.to_string_lossy().into_owned();
        let ledger = saved.as_ref().map_or_else(Ledger::default, |state| {
            Ledger::from_state(state, &root, &config.timezone_key)
        });
        let now = Instant::now();
        Job {
            config,
            notify,
            shared,
            root,
            ledger,
            position: saved.and_then(|state| state.position),
            watcher: None,
            status: DataStatus::Loading,
            scan_ms: None,
            dirty: true,
            pending: false,
            refreshed_day: 0,
            refreshed_at: now,
            saved_at: now,
        }
    }

    fn run(&mut self) {
        self.publish();
        let mut running = self.refresh();
        if running {
            self.publish();
            self.save();
        }
        while running {
            running = self.wait() && self.step();
        }
        // Lo que llegara justo antes de parar también se guarda.
        self.read_inbox();
        if self.dirty {
            self.save();
        }
    }

    /// Lo que toque hacer tras despertar. `false` si se canceló.
    fn step(&mut self) -> bool {
        let key = timezone_key();
        let zone_changed = key != self.config.timezone_key;
        if zone_changed {
            self.config.timezone_key = key;
            self.ledger = Ledger::default();
        }
        let elapsed = self.refreshed_at.elapsed();
        let due = zone_changed
            || (self.pending && elapsed >= Duration::from_millis(self.config.refresh_min_ms))
            || elapsed >= Duration::from_millis(self.config.rescan_ms)
            || self.today() != self.refreshed_day;
        if due && !self.refresh() {
            return false;
        }
        self.publish();
        if self.dirty && self.saved_at.elapsed() >= Duration::from_millis(self.config.save_ms) {
            self.save();
        }
        true
    }

    /// Duerme hasta el próximo plazo o aviso. `false` si hay que terminar.
    fn wait(&mut self) -> bool {
        let mut handles = [self.shared.wake as HANDLE; 2];
        let mut count = 1;
        if let Some(watcher) = &self.watcher {
            handles[1] = watcher.0.event();
            count = 2;
        }
        // SAFETY: los `count` primeros manejadores están abiertos durante toda la espera.
        let woken =
            unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, self.next_wait_ms()) };
        if woken == WAIT_OBJECT_0 {
            return self.read_inbox();
        }
        if woken == WAIT_OBJECT_0 + 1 {
            self.pending = true;
            if let Some(watcher) = &mut self.watcher
                && watcher.0.rearm().is_err()
            {
                self.watcher = None;
            }
        }
        true
    }

    fn next_wait_ms(&self) -> u32 {
        let left = |since: Instant, period_ms: u64| {
            let period = Duration::from_millis(period_ms);
            // Se redondea hacia arriba para no despertar justo antes del plazo.
            period.saturating_sub(since.elapsed()).as_millis() as i64 + 1
        };
        let now = (self.config.clock)();
        let mut wait = left(self.refreshed_at, self.config.rescan_ms);
        wait = wait.min(next_local_midnight_ms(now, self.config.offset.as_ref()) - now);
        if let Some(activity) = self.ledger.last_activity_ms() {
            let dims_in = activity + self.config.dim_after_ms - now;
            if dims_in > 0 {
                wait = wait.min(dims_in);
            }
        }
        if self.pending {
            wait = wait.min(left(self.refreshed_at, self.config.refresh_min_ms));
        }
        if self.dirty {
            wait = wait.min(left(self.saved_at, self.config.save_ms));
        }
        wait.clamp(1, i64::from(u32::MAX - 1)) as u32
    }

    /// Procesa los mensajes. `false` si pidieron parar.
    fn read_inbox(&mut self) -> bool {
        let messages = std::mem::take(&mut *lock(&self.shared.inbox));
        let mut keep_running = true;
        for message in messages {
            match message {
                WorkerMsg::Position(position) => {
                    self.position = Some(position);
                    self.dirty = true;
                }
                WorkerMsg::Stop => keep_running = false,
            }
        }
        keep_running
    }

    /// Lee lo nuevo. `false` si se canceló.
    fn refresh(&mut self) -> bool {
        // Antes de leer: lo que se escriba mientras tanto dejará el evento activo.
        if self.watcher.is_none() {
            let opened = DirWatcher::open(&self.config.root);
            self.watcher = opened.ok().map(DirWatcherOnThread);
        }
        let started = Instant::now();
        let now_ms = (self.config.clock)();
        let outcome = self.ledger.refresh(&ScanConfig {
            root: &self.config.root,
            now_ms,
            until_ms: None,
            offset: self.config.offset.as_ref(),
            cancel: &self.shared.cancel,
        });
        self.status = match outcome {
            Ok(changed) => {
                self.dirty |= changed;
                self.ledger.status()
            }
            Err(ScanError::Cancelled) => {
                self.dirty = true;
                return false;
            }
            Err(ScanError::RootMissing | ScanError::Io(_)) => {
                self.watcher = None;
                DataStatus::NoData
            }
        };
        self.scan_ms
            .get_or_insert(started.elapsed().as_millis() as u64);
        self.pending = false;
        self.refreshed_day = local_day(now_ms, self.config.offset.as_ref());
        self.refreshed_at = Instant::now();
        true
    }

    fn today(&self) -> LocalDay {
        local_day((self.config.clock)(), self.config.offset.as_ref())
    }

    /// Deja el resumen en la casilla y avisa, solo si cambió.
    fn publish(&self) {
        let now = (self.config.clock)();
        let activity_ms = self.ledger.last_activity_ms();
        let (today, week) = self.ledger.today_and_week(self.today());
        let recent = activity_ms.is_some_and(|at| now - at < self.config.dim_after_ms);
        let summary = Summary {
            status: self.status,
            today,
            week,
            activity_ms,
            idle: self.status != DataStatus::Loading && !recent,
            scan_ms: self.scan_ms.unwrap_or(0),
        };
        let previous = lock(&self.shared.latest).replace(summary);
        if previous != Some(summary) {
            (self.notify)();
        }
    }

    fn save(&mut self) {
        let position = self.position.clone();
        let state = self
            .ledger
            .to_state(&self.root, &self.config.timezone_key, position);
        // Si falla, sigue pendiente y se reintenta en el siguiente plazo.
        self.dirty = save(&self.config.state_dir, &state).is_err();
        self.saved_at = Instant::now();
    }
}
