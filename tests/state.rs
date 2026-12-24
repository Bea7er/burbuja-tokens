//! Guardado, reanudación y rechazo de estados dudosos.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use burbuja::calendar::{FixedOffset, local_day, parse_rfc3339_ms};
use burbuja::geometry::Edge;
use burbuja::scan::{Ledger, ScanConfig};
use burbuja::state::{FileState, Position, RecentId, SCHEMA, State, load, save};
use burbuja::usage::Counts;

const OFFSET: FixedOffset = FixedOffset(-180);

fn now() -> i64 {
    parse_rfc3339_ms("2026-12-22T21:00:00Z").expect("fecha válida")
}

fn refresh(ledger: &mut Ledger, root: &Path) {
    ledger
        .refresh(&ScanConfig {
            root,
            now_ms: now(),
            until_ms: None,
            offset: &OFFSET,
            cancel: &AtomicBool::new(false),
        })
        .expect("la raíz existe");
}

fn input_today(ledger: &Ledger) -> u64 {
    ledger.today_and_week(local_day(now(), &OFFSET)).0.input
}

fn basico() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests\\fixtures\\basico")
}

fn position() -> Position {
    Position {
        edge: Edge::Right,
        vertical: 0.1 + 0.2,
        monitor: "\\\\.\\DISPLAY1".to_owned(),
    }
}

fn sample() -> State {
    let counts = Counts {
        input: 1,
        output: 2,
        cache_creation: 3,
        cache_read: 4,
    };
    State {
        schema: SCHEMA,
        tz: "zona|0".to_owned(),
        root: "C:\\raiz".to_owned(),
        position: Some(position()),
        files: vec![FileState {
            path: "proyecto\\sesion.jsonl".to_owned(),
            offset: 10,
            size: 12,
            mtime_ms: 1_797_897_600_000,
            usage_lines: 1,
            bad_lines: 0,
            recent: vec![RecentId {
                hash: u64::MAX,
                counts,
            }],
        }],
        days: BTreeMap::from([
            ("2026-12-21".to_owned(), counts),
            ("2026-12-22".to_owned(), counts),
        ]),
        usage_lines: 1,
        unique_ids: 1,
        bad_lines: 0,
    }
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("crear carpeta");
    for entry in fs::read_dir(from).expect("leer carpeta") {
        let entry = entry.expect("leer entrada");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::write(&target, fs::read(entry.path()).expect("leer")).expect("copiar");
        }
    }
}

#[test]
fn ida_y_vuelta() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let state = sample();
    save(folder.path(), &state).expect("guardar");
    assert_eq!(load(folder.path()), Some(state.clone()));
    let ledger = Ledger::from_state(&state, &state.root, &state.tz);
    let again = ledger.to_state(&state.root, &state.tz, state.position.clone());
    assert_eq!(again, state);
}

#[test]
fn reanuda_sin_releer() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let (root, state_dir) = (folder.path().join("raiz"), folder.path().join("estado"));
    copy_tree(&basico(), &root);
    let mut ledger = Ledger::default();
    refresh(&mut ledger, &root);
    save(&state_dir, &ledger.to_state("r", "z", None)).expect("guardar");

    let state = load(&state_dir).expect("estado guardado");
    let mut resumed = Ledger::from_state(&state, "r", "z");
    assert_eq!(resumed, ledger);

    // Los bytes ya leídos se estropean sin cambiar su longitud: si se releyeran, se notaría.
    let path = root.join("proyecto-a\\sesion-1.jsonl");
    let mut bytes = fs::read(&path).expect("leer copia");
    bytes.iter_mut().for_each(|byte| {
        if *byte != b'\n' {
            *byte = b'#';
        }
    });
    fs::write(&path, bytes).expect("estropear copia");
    let mut file = OpenOptions::new()
        .append(true)
        .open(&path)
        .expect("abrir copia");
    for (id, input) in [("msg_a4", 1), ("msg_nuevo", 7)] {
        writeln!(
            file,
            r#"{{"type":"assistant","timestamp":"2026-12-22T13:00:00Z","message":{{"id":"{id}","usage":{{"input_tokens":{input},"output_tokens":0}}}}}}"#
        )
        .expect("añadir");
    }
    drop(file);
    refresh(&mut resumed, &root);
    assert_eq!(input_today(&resumed), 163 + 7);
    let state = resumed.to_state("r", "z", None);
    assert_eq!((state.usage_lines, state.unique_ids), (12, 9));
    assert_eq!(state.bad_lines, 2);
}

#[test]
fn estado_corrupto() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    assert_eq!(load(folder.path()), None);
    for bytes in [&b"\xff\x00 sin sentido"[..], b""] {
        fs::write(folder.path().join("state.json"), bytes).expect("escribir");
        assert_eq!(load(folder.path()), None);
    }
}

#[test]
fn otro_esquema() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let mut state = sample();
    state.schema = 99;
    save(folder.path(), &state).expect("guardar");
    assert_eq!(load(folder.path()), None);
}

#[test]
fn cambia_zona_conserva_posicion() {
    let state = sample();
    let ledger = Ledger::from_state(&state, &state.root, "otra zona");
    assert_eq!(ledger, Ledger::default());
    assert_eq!(state.position, Some(position()));
}

#[test]
fn sin_temporal_tras_guardar() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    for _ in 0..2 {
        save(folder.path(), &sample()).expect("guardar");
    }
    assert!(folder.path().join("state.json").exists());
    assert!(!folder.path().join("state.json.tmp").exists());
}

#[test]
fn sin_contenido_de_mensajes() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let mut ledger = Ledger::default();
    refresh(&mut ledger, &basico());
    save(folder.path(), &ledger.to_state("r", "z", Some(position()))).expect("guardar");
    let text = fs::read_to_string(folder.path().join("state.json")).expect("leer");
    assert!(text.contains("sesion-1.jsonl"));
    assert!(!text.contains("texto-sintetico"));
}
