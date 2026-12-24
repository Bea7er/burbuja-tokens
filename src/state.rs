//! `state.json`: contadores, desplazamientos y posición. Nunca texto de los mensajes.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::geometry::Edge;
use crate::usage::Counts;

/// Sube con cualquier cambio de los structs de abajo: otro valor significa reconstruir.
pub const SCHEMA: u32 = 1;

const FILE_NAME: &str = "state.json";
const TEMPORARY_NAME: &str = "state.json.tmp";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub schema: u32,
    /// Huella de zona horaria; si cambia, se reconstruyen los recuentos.
    pub tz: String,
    /// Raíz absoluta leída; si cambia, se reconstruyen los recuentos.
    pub root: String,
    pub position: Option<Position>,
    pub files: Vec<FileState>,
    /// Clave "AAAA-MM-DD" en hora local. Como máximo 8 días.
    pub days: BTreeMap<String, Counts>,
    pub usage_lines: u64,
    pub unique_ids: u64,
    pub bad_lines: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub edge: Edge,
    /// 0.0 arriba .. 1.0 abajo, dentro del recorrido posible.
    pub vertical: f64,
    /// `szDevice`, por ejemplo `\\.\DISPLAY1`.
    pub monitor: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileState {
    /// Relativa a la raíz, con '\'.
    pub path: String,
    /// Byte siguiente al último '\n' consumido.
    pub offset: u64,
    /// Tamaño visto en la última lectura.
    pub size: u64,
    pub mtime_ms: i64,
    pub usage_lines: u64,
    pub bad_lines: u64,
    /// Hasta 64, del más antiguo al más nuevo.
    pub recent: Vec<RecentId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentId {
    pub hash: u64,
    pub counts: Counts,
}

/// `%USERPROFILE%\.burbuja`. Fuera de AppData: una app empaquetada podría virtualizarlo.
pub fn default_state_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".burbuja"))
}

/// `None` si falta, no se puede leer, no es JSON válido o el esquema no es `SCHEMA`.
pub fn load(state_dir: &Path) -> Option<State> {
    let file = File::open(state_dir.join(FILE_NAME)).ok()?;
    let state: State = serde_json::from_reader(BufReader::new(file)).ok()?;
    (state.schema == SCHEMA).then_some(state)
}

/// Guardado atómico: temporal, volcado a disco y renombrado.
pub fn save(state_dir: &Path, state: &State) -> io::Result<()> {
    fs::create_dir_all(state_dir)?;
    let temporary = state_dir.join(TEMPORARY_NAME);
    let mut writer = BufWriter::new(File::create(&temporary)?);
    serde_json::to_writer(&mut writer, state)?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    fs::rename(temporary, state_dir.join(FILE_NAME))
}
