//! Recorrido y contabilidad con la fixture fija y con ficheros temporales.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use burbuja::calendar::{FixedOffset, local_day, parse_rfc3339_ms};
use burbuja::scan::{DataStatus, Ledger, ScanConfig, ScanError};
use burbuja::usage::Counts;

const NOW: &str = "2026-12-22T21:00:00Z";
const OFFSET: FixedOffset = FixedOffset(-180);

fn ms(text: &str) -> i64 {
    parse_rfc3339_ms(text).expect("fecha válida")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests\\fixtures")
        .join(name)
}

fn refresh(ledger: &mut Ledger, root: &Path, until_ms: Option<i64>) -> Result<bool, ScanError> {
    ledger.refresh(&ScanConfig {
        root,
        now_ms: ms(NOW),
        until_ms,
        offset: &OFFSET,
        cancel: &AtomicBool::new(false),
    })
}

fn scan(root: &Path) -> Ledger {
    let mut ledger = Ledger::default();
    refresh(&mut ledger, root, None).expect("la raíz existe");
    ledger
}

fn totals(ledger: &Ledger) -> (Counts, Counts) {
    ledger.today_and_week(local_day(ms(NOW), &OFFSET))
}

fn counts(input: u64, output: u64, cache_creation: u64, cache_read: u64) -> Counts {
    Counts {
        input,
        output,
        cache_creation,
        cache_read,
    }
}

fn line(id: &str, input: u64) -> String {
    format!(
        "{{\"type\":\"assistant\",\"timestamp\":\"2026-12-22T12:00:00Z\",\"message\":{{\"id\":\"{id}\",\"usage\":{{\"input_tokens\":{input},\"output_tokens\":0}}}}}}\n"
    )
}

fn append(path: &Path, text: &str) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .expect("abrir para añadir");
    file.write_all(text.as_bytes()).expect("añadir");
}

#[test]
fn fixture_basica() {
    let ledger = scan(&fixture("basico"));
    let (today, week) = totals(&ledger);
    assert_eq!(today, counts(163, 96, 370, 4130));
    assert_eq!(week, counts(1664, 898, 4073, 44934));
    assert_eq!((today.headline(), week.headline()), (629, 6635));
    let report = ledger.totals(ledger.status(), local_day(ms(NOW), &OFFSET));
    assert_eq!((report.usage_lines, report.unique_ids), (10, 8));
    assert_eq!((report.bad_lines, report.files), (2, 3));
    assert_eq!(report.status, DataStatus::Ok);
}

#[test]
fn corte_until() {
    let mut ledger = Ledger::default();
    let until = ms("2026-12-22T12:00:05.000Z");
    refresh(&mut ledger, &fixture("basico"), Some(until)).expect("la raíz existe");
    assert_eq!(totals(&ledger).0, counts(110, 27, 300, 4050));
}

#[test]
fn lectura_incremental() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let path = folder.path().join("a.jsonl");
    fs::write(&path, line("uno", 5)).expect("escribir");
    let mut ledger = scan(folder.path());
    assert_eq!(totals(&ledger).0.input, 5);
    assert!(!refresh(&mut ledger, folder.path(), None).expect("la raíz existe"));

    let next = line("dos", 7);
    let (start, rest) = next.split_at(next.len() / 2);
    append(&path, start);
    refresh(&mut ledger, folder.path(), None).expect("la raíz existe");
    assert_eq!(totals(&ledger).0.input, 5);
    append(&path, rest);
    for _ in 0..2 {
        refresh(&mut ledger, folder.path(), None).expect("la raíz existe");
        assert_eq!(totals(&ledger).0.input, 12);
    }
}

#[test]
fn fichero_que_encoge() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let path = folder.path().join("a.jsonl");
    fs::write(&path, line("uno", 5) + &line("dos", 7)).expect("escribir");
    fs::write(folder.path().join("b.jsonl"), line("tres", 100)).expect("escribir");
    let mut ledger = scan(folder.path());
    fs::write(&path, line("otro", 9)).expect("reescribir");
    assert!(refresh(&mut ledger, folder.path(), None).expect("la raíz existe"));
    assert_eq!(totals(&ledger).0.input, 109);
    assert_eq!(ledger, scan(folder.path()));
}

#[test]
fn fichero_borrado_conserva_dias() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let path = folder.path().join("a.jsonl");
    let aside = folder.path().join("a.aparte");
    fs::write(&path, line("uno", 5)).expect("escribir");
    let mut ledger = scan(folder.path());
    fs::rename(&path, &aside).expect("apartar");
    refresh(&mut ledger, folder.path(), None).expect("la raíz existe");
    assert_eq!(totals(&ledger).0.input, 5);
    fs::copy(&aside, &path).expect("reaparecer");
    refresh(&mut ledger, folder.path(), None).expect("la raíz existe");
    assert_eq!(totals(&ledger).0.input, 5);
}

#[test]
fn ruta_larga() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let mut deep = folder.path().to_path_buf();
    while deep.as_os_str().len() <= 300 {
        deep.push("carpeta-con-un-nombre-bastante-largo");
    }
    fs::create_dir_all(&deep).expect("crear carpetas");
    fs::write(deep.join("a.jsonl"), line("uno", 5)).expect("escribir");
    assert_eq!(totals(&scan(folder.path())).0.input, 5);
}

#[test]
fn formato_desconocido() {
    let ledger = scan(&fixture("desconocido"));
    assert_eq!(ledger.status(), DataStatus::NoData);
}

#[test]
fn raiz_vacia_y_ausente() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let ledger = scan(folder.path());
    assert_eq!(ledger.status(), DataStatus::Ok);
    assert_eq!(totals(&ledger), (Counts::default(), Counts::default()));

    let missing = folder.path().join("no-existe");
    let outcome = refresh(&mut Ledger::default(), &missing, None);
    assert!(matches!(outcome, Err(ScanError::RootMissing)));
    let output = Command::new(env!("CARGO_BIN_EXE_burbuja-cli"))
        .args(["totals", "--json", "--root"])
        .arg(&missing)
        .output()
        .expect("lanzar la CLI");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    assert!(text.starts_with(r#"{"status":"no_data""#), "{text}");
}
