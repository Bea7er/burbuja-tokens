//! Hilo de datos sin ventanas: carpetas temporales y reloj inyectado.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use burbuja::calendar::{
    DAY_MS, FixedOffset, format_day, format_hh_mm, local_day, now_ms, timezone_key,
};
use burbuja::geometry::Edge;
use burbuja::scan::DataStatus;
use burbuja::state::{Position, load};
use burbuja::worker::{Summary, Worker, WorkerConfig, WorkerMsg};

const UTC: FixedOffset = FixedOffset(0);

/// Raíz y estado en carpetas hermanas dentro de `folder`.
fn config(folder: &Path, rescan_ms: u64) -> WorkerConfig {
    WorkerConfig {
        root: folder.join("raiz"),
        state_dir: folder.join("estado"),
        dim_after_ms: 600_000,
        refresh_min_ms: 50,
        rescan_ms,
        save_ms: 30_000,
        timezone_key: timezone_key(),
        offset: Box::new(UTC),
        clock: Box::new(now_ms),
    }
}

fn start(config: WorkerConfig) -> Worker {
    Worker::start(config, None, Box::new(|| {})).expect("arrancar el hilo")
}

fn line(id: &str, unix_ms: i64, input: u64) -> String {
    let day = format_day(local_day(unix_ms, &UTC));
    let time = format_hh_mm(unix_ms, &UTC);
    format!(
        "{{\"type\":\"assistant\",\"timestamp\":\"{day}T{time}:00Z\",\"message\":{{\"id\":\"{id}\",\"usage\":{{\"input_tokens\":{input},\"output_tokens\":0}}}}}}\n"
    )
}

fn write_log(folder: &Path, text: &str) {
    let project = folder.join("raiz\\proyecto");
    fs::create_dir_all(&project).expect("crear carpeta");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(project.join("sesion.jsonl"))
        .expect("abrir registro");
    file.write_all(text.as_bytes()).expect("escribir registro");
}

fn wait_for(worker: &Worker, what: &str, ready: impl Fn(&Summary) -> bool) -> Summary {
    let start = Instant::now();
    loop {
        let latest = worker.latest();
        if let Some(summary) = latest.filter(|summary| ready(summary)) {
            return summary;
        }
        let expired = start.elapsed() > Duration::from_secs(10);
        assert!(!expired, "sin {what}: {latest:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn is_ok(summary: &Summary) -> bool {
    summary.status == DataStatus::Ok
}

#[test]
fn detecta_linea_nueva() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    write_log(folder.path(), &line("uno", now_ms(), 5));
    let worker = start(config(folder.path(), 60_000));
    wait_for(&worker, "primera lectura", |s| {
        is_ok(s) && s.week.input == 5
    });
    write_log(folder.path(), &line("dos", now_ms(), 7));
    wait_for(&worker, "línea nueva", |s| s.week.input == 12);
}

#[test]
fn rescan_de_respaldo() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let worker = start(config(folder.path(), 200));
    wait_for(&worker, "aviso de raíz ausente", |s| {
        s.status == DataStatus::NoData
    });
    write_log(folder.path(), &line("uno", now_ms(), 5));
    wait_for(&worker, "raíz nueva", |s| is_ok(s) && s.week.input == 5);
}

#[test]
fn cambio_de_dia() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let before_midnight = (local_day(now_ms(), &UTC) + 1) * DAY_MS - 60_000;
    write_log(folder.path(), &line("uno", before_midnight, 5));
    let clock = Arc::new(AtomicI64::new(before_midnight));
    let shared = Arc::clone(&clock);
    let worker = start(WorkerConfig {
        clock: Box::new(move || shared.load(Ordering::Relaxed)),
        ..config(folder.path(), 200)
    });
    wait_for(&worker, "hoy", |s| is_ok(s) && s.today.input == 5);
    clock.fetch_add(120_000, Ordering::Relaxed);
    let after = wait_for(&worker, "cambio de día", |s| s.today.input == 0);
    assert_eq!(after.week.input, 5);
}

#[test]
fn se_atenua() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    write_log(folder.path(), &line("uno", now_ms(), 5));
    let ahead = Arc::new(AtomicI64::new(0));
    let shared = Arc::clone(&ahead);
    let worker = start(WorkerConfig {
        clock: Box::new(move || now_ms() + shared.load(Ordering::Relaxed)),
        ..config(folder.path(), 200)
    });
    let awake = wait_for(&worker, "primera lectura", is_ok);
    assert!(!awake.idle);
    ahead.store(11 * 60_000, Ordering::Relaxed);
    let idle = wait_for(&worker, "atenuación", |s| s.idle);
    assert_eq!((idle.status, idle.week), (awake.status, awake.week));
}

#[test]
fn parada_rapida() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    let filler = format!(
        "{{\"type\":\"user\",\"message\":\"{}\"}}\n",
        "x".repeat(50_000)
    );
    write_log(folder.path(), &filler.repeat(1_000));
    let mut worker = start(config(folder.path(), 60_000));
    std::thread::sleep(Duration::from_millis(100));
    let reading = worker.latest().map(|summary| summary.status);
    assert_eq!(reading, Some(DataStatus::Loading));
    let start = Instant::now();
    worker.stop();
    worker.stop();
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn guarda_posicion_al_salir() {
    let folder = tempfile::tempdir().expect("carpeta temporal");
    write_log(folder.path(), &line("uno", now_ms(), 5));
    let mut worker = start(config(folder.path(), 60_000));
    wait_for(&worker, "primera lectura", is_ok);
    let position = Position {
        edge: Edge::Left,
        vertical: 0.25,
        monitor: "\\\\.\\DISPLAY1".to_owned(),
    };
    worker.send(WorkerMsg::Position(position.clone()));
    worker.stop();
    let state = load(&folder.path().join("estado")).expect("estado guardado");
    assert_eq!(state.position, Some(position));
    assert_eq!(state.usage_lines, 1);
}
