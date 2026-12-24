//! Recorrido de los registros y contabilidad por día. Solo lee; nunca acumula una línea.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::calendar::{DAY_MS, LocalDay, UtcOffset, format_day, local_day, parse_day};
use crate::line_reader::{LineEnd, LineReader};
use crate::state::{FileState, Position, RecentId, SCHEMA, State};
use crate::usage::{Counts, LineOutcome, RecentIds, UsageRecord, parse_line};

/// Un fichero sin cambios desde hace más tiempo no puede aportar nada a los 7 días.
pub const RECENT_FILES_MS: i64 = 8 * DAY_MS;

const BUFFER_BYTES: usize = 65_536;
/// Líneas malas sin ninguna buena, en el fichero más reciente, que delatan otro formato.
const BAD_LINES_LIMIT: u64 = 3;

pub struct ScanConfig<'a> {
    /// Ruta absoluta.
    pub root: &'a Path,
    pub now_ms: i64,
    /// Lo posterior no se cuenta. Solo lo usa la CLI.
    pub until_ms: Option<i64>,
    pub offset: &'a dyn UtcOffset,
    pub cancel: &'a AtomicBool,
}

#[derive(Debug)]
pub enum ScanError {
    RootMissing,
    Cancelled,
    Io(io::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DataStatus {
    Loading,
    Ok,
    NoData,
}

pub struct LogFile {
    pub path: PathBuf,
    /// Relativa a la raíz, con '\'.
    pub relative: String,
    pub size: u64,
    pub mtime_ms: i64,
}

/// Recursivo; omite en silencio lo que desaparezca o no se pueda abrir; no sigue enlaces.
pub fn walk_logs(root: &Path) -> Result<Vec<LogFile>, ScanError> {
    let first = fs::read_dir(root).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => ScanError::RootMissing,
        _ => ScanError::Io(error),
    })?;
    let mut found = Vec::new();
    let mut open = Some(first);
    let mut folders = Vec::new();
    loop {
        for entry in open.into_iter().flatten().map_while(Result::ok) {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                found.extend(log_file(root, entry.path()));
            }
        }
        let Some(folder) = folders.pop() else {
            return Ok(found);
        };
        open = fs::read_dir(folder).ok();
    }
}

fn log_file(root: &Path, path: PathBuf) -> Option<LogFile> {
    let relative = path.strip_prefix(root).ok()?.to_string_lossy().into_owned();
    if !relative.ends_with(".jsonl") {
        return None;
    }
    // No `DirEntry::metadata`: NTFS retrasa esa copia mientras otro proceso escribe.
    let metadata = fs::metadata(&path).ok()?;
    let modified = metadata.modified().ok()?;
    let mtime_ms = modified
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64);
    Some(LogFile {
        path,
        relative,
        size: metadata.len(),
        mtime_ms,
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
struct FileLedger {
    /// Byte siguiente al último '\n' consumido.
    offset: u64,
    size: u64,
    mtime_ms: i64,
    usage_lines: u64,
    bad_lines: u64,
    recent: RecentIds,
}

/// Recuento por fichero y por día.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Ledger {
    files: BTreeMap<String, FileLedger>,
    days: BTreeMap<LocalDay, Counts>,
    usage_lines: u64,
    unique_ids: u64,
    bad_lines: u64,
}

impl Ledger {
    /// Pone al día el recuento. Devuelve si algo cambió.
    pub fn refresh(&mut self, config: &ScanConfig) -> Result<bool, ScanError> {
        let oldest = config.now_ms - RECENT_FILES_MS;
        let mut logs = walk_logs(config.root)?;
        logs.retain(|log| log.mtime_ms >= oldest);

        let mut changed = false;
        let shrunk = |log: &LogFile| {
            let known = self.files.get(&log.relative);
            known.is_some_and(|file| log.size < file.offset)
        };
        if logs.iter().any(shrunk) {
            *self = Ledger::default();
            changed = true;
        }
        for log in &logs {
            changed |= self.read_file(log, config)?;
        }

        let today = local_day(config.now_ms, config.offset);
        let before = (self.files.len(), self.days.len());
        self.files.retain(|_, file| file.mtime_ms >= oldest);
        self.days.retain(|day, _| *day >= today - 7);
        Ok(changed || before != (self.files.len(), self.days.len()))
    }

    /// Lee lo añadido a un fichero. Si no se puede abrir, lo deja para el refresco siguiente.
    fn read_file(&mut self, log: &LogFile, config: &ScanConfig) -> Result<bool, ScanError> {
        let start = match self.files.get(&log.relative) {
            Some(file) if (file.size, file.mtime_ms) == (log.size, log.mtime_ms) => {
                return Ok(false);
            }
            Some(file) => file.offset,
            None => 0,
        };
        let Ok(mut source) = File::open(&log.path) else {
            return Ok(false);
        };
        if source.seek(SeekFrom::Start(start)).is_err() {
            return Ok(false);
        }
        let mut reader = LineReader::new(BufReader::with_capacity(BUFFER_BYTES, source));

        let today = local_day(config.now_ms, config.offset);
        let file = self.files.entry(log.relative.clone()).or_default();
        file.mtime_ms = log.mtime_ms;
        // Hasta terminar, el tamaño anotado es el leído: si se interrumpe, se continúa después.
        file.size = file.offset;
        loop {
            if config.cancel.load(Ordering::Relaxed) {
                return Err(ScanError::Cancelled);
            }
            reader.begin_line();
            let Ok(outcome) = parse_line(&mut reader) else {
                return Ok(true);
            };
            let Ok((end, bytes)) = reader.finish_line() else {
                return Ok(true);
            };
            if end != LineEnd::Newline {
                break;
            }
            file.offset += bytes;
            file.size = file.offset;
            if bytes <= 2 {
                continue; // línea en blanco
            }
            match outcome {
                LineOutcome::Usage(record) => {
                    if config.until_ms.is_some_and(|until| record.unix_ms > until) {
                        continue;
                    }
                    file.usage_lines += 1;
                    self.usage_lines += 1;
                    let (extra, is_new) = file.recent.observe(record.id_hash, record.counts);
                    self.unique_ids += u64::from(is_new);
                    add_to_day(&mut self.days, today, &record, &extra, config.offset);
                }
                LineOutcome::Ignored => {}
                LineOutcome::Unrecognized | LineOutcome::Malformed => {
                    file.bad_lines += 1;
                    self.bad_lines += 1;
                }
            }
        }
        file.size = log.size;
        Ok(true)
    }

    /// `Ok` o `NoData`; `Loading` lo decide quien todavía no ha leído.
    pub fn status(&self) -> DataStatus {
        let newest = self.files.values().max_by_key(|file| file.mtime_ms);
        let newest_unknown =
            newest.is_some_and(|file| file.bad_lines >= BAD_LINES_LIMIT && file.usage_lines == 0);
        if newest_unknown || (self.bad_lines > 0 && self.usage_lines == 0) {
            DataStatus::NoData
        } else {
            DataStatus::Ok
        }
    }

    /// Hoy, y la suma de hoy y los 6 días anteriores.
    pub fn today_and_week(&self, today: LocalDay) -> (Counts, Counts) {
        let mut week = Counts::default();
        for counts in self.days.range(today - 6..=today).map(|(_, counts)| counts) {
            week.accumulate(counts);
        }
        (self.days.get(&today).copied().unwrap_or_default(), week)
    }

    /// Mayor fecha de modificación vista.
    pub fn last_activity_ms(&self) -> Option<i64> {
        self.files.values().map(|file| file.mtime_ms).max()
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Ledger vacío si `tz` o `root` no coinciden con los actuales.
    pub fn from_state(state: &State, root: &str, tz: &str) -> Ledger {
        if state.root != root || state.tz != tz {
            return Ledger::default();
        }
        let files = state.files.iter().map(|file| {
            let recent = file.recent.iter().map(|id| (id.hash, id.counts));
            let ledger = FileLedger {
                offset: file.offset,
                size: file.size,
                mtime_ms: file.mtime_ms,
                usage_lines: file.usage_lines,
                bad_lines: file.bad_lines,
                recent: RecentIds::from_entries(recent),
            };
            (file.path.clone(), ledger)
        });
        let days = state.days.iter();
        Ledger {
            files: files.collect(),
            days: days
                .filter_map(|(day, counts)| Some((parse_day(day)?, *counts)))
                .collect(),
            usage_lines: state.usage_lines,
            unique_ids: state.unique_ids,
            bad_lines: state.bad_lines,
        }
    }

    pub fn to_state(&self, root: &str, tz: &str, position: Option<Position>) -> State {
        let files = self.files.iter().map(|(path, file)| {
            let recent = file.recent.entries();
            FileState {
                path: path.clone(),
                offset: file.offset,
                size: file.size,
                mtime_ms: file.mtime_ms,
                usage_lines: file.usage_lines,
                bad_lines: file.bad_lines,
                recent: recent
                    .map(|&(hash, counts)| RecentId { hash, counts })
                    .collect(),
            }
        });
        let days = self.days.iter();
        State {
            schema: SCHEMA,
            tz: tz.to_owned(),
            root: root.to_owned(),
            position,
            files: files.collect(),
            days: days
                .map(|(day, counts)| (format_day(*day), *counts))
                .collect(),
            usage_lines: self.usage_lines,
            unique_ids: self.unique_ids,
            bad_lines: self.bad_lines,
        }
    }

    pub fn totals(&self, status: DataStatus, today: LocalDay) -> TotalsReport {
        let (today, week) = self.today_and_week(today);
        TotalsReport {
            status,
            today: today.into(),
            week: week.into(),
            usage_lines: self.usage_lines,
            unique_ids: self.unique_ids,
            bad_lines: self.bad_lines,
            files: self.file_count(),
        }
    }
}

fn add_to_day(
    days: &mut BTreeMap<LocalDay, Counts>,
    today: LocalDay,
    record: &UsageRecord,
    extra: &Counts,
    offset: &dyn UtcOffset,
) {
    let day = local_day(record.unix_ms, offset);
    if (today - 7..=today).contains(&day) && *extra != Counts::default() {
        days.entry(day).or_default().accumulate(extra);
    }
}

/// Raíz por defecto: la de Claude Code, respetando `CLAUDE_CONFIG_DIR`.
pub fn default_root() -> Option<PathBuf> {
    let variable = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let base = match variable("CLAUDE_CONFIG_DIR") {
        Some(folder) => PathBuf::from(folder),
        None => PathBuf::from(variable("USERPROFILE")?).join(".claude"),
    };
    Some(base.join("projects"))
}

/// Forma JSON de `totals --json`; el orden de los campos es parte del contrato.
#[derive(Serialize)]
pub struct TotalsReport {
    pub status: DataStatus,
    pub today: CountsReport,
    pub week: CountsReport,
    pub usage_lines: u64,
    pub unique_ids: u64,
    pub bad_lines: u64,
    pub files: usize,
}

#[derive(Serialize)]
pub struct CountsReport {
    pub input: u64,
    pub output: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
    pub headline: u64,
}

impl From<Counts> for CountsReport {
    fn from(counts: Counts) -> Self {
        Self {
            input: counts.input,
            output: counts.output,
            cache_creation: counts.cache_creation,
            cache_read: counts.cache_read,
            headline: counts.headline(),
        }
    }
}
