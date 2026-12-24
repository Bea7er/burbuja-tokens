//! LineReader, parse_line y RecentIds, con datos sintéticos.

use std::io::{BufReader, Cursor};

use burbuja::line_reader::{LineEnd, LineReader};
use burbuja::usage::{Counts, LineOutcome, RecentIds, UsageRecord, WINDOW, fnv1a64, parse_line};

const VALIDA: &str = r#"{"type":"assistant","timestamp":"2026-12-22T00:00:00.988Z","message":{"id":"msg_x","model":"claude-prueba","usage":{"input_tokens":1,"output_tokens":2,"cache_creation_input_tokens":3,"cache_read_input_tokens":4}}}"#;

fn counts(input: u64, output: u64, cache_creation: u64, cache_read: u64) -> Counts {
    Counts {
        input,
        output,
        cache_creation,
        cache_read,
    }
}

fn parse(text: &str) -> LineOutcome {
    parse_line(text.as_bytes()).expect("leer de memoria no falla")
}

fn usage(outcome: LineOutcome) -> UsageRecord {
    match outcome {
        LineOutcome::Usage(record) => record,
        other => panic!("se esperaba Usage y llegó {other:?}"),
    }
}

/// Línea `assistant` con el objeto `usage` indicado.
fn with_usage(usage: &str) -> String {
    format!(
        r#"{{"type":"assistant","timestamp":"2026-12-22T00:00:00Z","message":{{"id":"m","model":"claude-prueba","usage":{usage}}}}}"#
    )
}

/// Un paso completo del bucle de lectura.
fn next<R: std::io::BufRead>(reader: &mut LineReader<R>) -> (LineOutcome, LineEnd, u64) {
    reader.begin_line();
    let outcome = parse_line(&mut *reader).expect("leer de memoria no falla");
    let (end, bytes) = reader.finish_line().expect("leer de memoria no falla");
    (outcome, end, bytes)
}

#[test]
fn orden_de_claves_indiferente() {
    let invertida = r#"{"message":{"usage":{"cache_read_input_tokens":4,"output_tokens":2,"cache_creation_input_tokens":3,"input_tokens":1},"model":"claude-prueba","id":"msg_x"},"timestamp":"2026-12-22T00:00:00.988Z","type":"assistant"}"#;
    let habitual = usage(parse(VALIDA));
    assert_eq!(habitual.counts, counts(1, 2, 3, 4));
    assert_eq!(habitual.unix_ms, 1_797_897_600_988);
    assert_eq!(usage(parse(invertida)), habitual);
}

#[test]
fn cache_ausente_vale_cero() {
    let record = usage(parse(&with_usage(
        r#"{"input_tokens":3,"output_tokens":4}"#,
    )));
    assert_eq!(record.counts, counts(3, 4, 0, 0));
}

#[test]
fn sintetico_y_usuario_se_ignoran() {
    let sintetico = VALIDA.replace("claude-prueba", "<synthetic>");
    assert_eq!(parse(&sintetico), LineOutcome::Ignored);
    let usuario = VALIDA.replace(r#""type":"assistant""#, r#""type":"user""#);
    assert_eq!(parse(&usuario), LineOutcome::Ignored);
}

#[test]
fn assistant_sin_usage() {
    let line = r#"{"type":"assistant","timestamp":"2026-12-22T00:00:00Z","message":{"id":"m","model":"claude-prueba"}}"#;
    assert_eq!(parse(line), LineOutcome::Unrecognized);
}

#[test]
fn otro_tipo_en_linea_ajena() {
    for line in [
        r#"{"message":"hola","type":"system"}"#,
        r#"{"type":"user","timestamp":5,"message":[1,{"a":2}]}"#,
        r#"{"type":7}"#,
        "[1,2]",
    ] {
        assert_eq!(parse(line), LineOutcome::Ignored, "{line}");
    }
}

#[test]
fn otro_tipo_en_assistant() {
    let lines = [
        r#"{"message":"hola","type":"assistant"}"#.to_owned(),
        r#"{"type":"assistant","message":"hola"}"#.to_owned(),
        with_usage(r#"{"input_tokens":"3","output_tokens":4}"#),
        with_usage(r#"{"input_tokens":3,"output_tokens":4,"cache_read_input_tokens":"4"}"#),
    ];
    for line in lines {
        assert_eq!(parse(&line), LineOutcome::Unrecognized, "{line}");
    }
}

#[test]
fn cache_null_vale_cero() {
    let line = with_usage(r#"{"input_tokens":3,"output_tokens":4,"cache_read_input_tokens":null}"#);
    assert_eq!(usage(parse(&line)).counts, counts(3, 4, 0, 0));
}

#[test]
fn json_cortado() {
    assert_eq!(parse(r#"{"type":"assistant","#), LineOutcome::Malformed);
}

#[test]
fn linea_de_cinco_megas() {
    let larga = format!(
        "{{\"type\":\"user\",\"message\":\"{}\"}}\n",
        "x".repeat(5_000_000)
    );
    let texto = format!("{larga}{VALIDA}\n");
    let mut reader = LineReader::new(BufReader::with_capacity(65_536, Cursor::new(texto)));
    let (outcome, end, bytes) = next(&mut reader);
    assert_eq!(outcome, LineOutcome::Ignored);
    assert_eq!((end, bytes), (LineEnd::Newline, larga.len() as u64));
    let (outcome, end, bytes) = next(&mut reader);
    assert_eq!(usage(outcome).counts, counts(1, 2, 3, 4));
    assert_eq!((end, bytes), (LineEnd::Newline, VALIDA.len() as u64 + 1));
}

#[test]
fn ultima_linea_sin_salto() {
    let mut reader = LineReader::new(Cursor::new(VALIDA));
    let (_, end, bytes) = next(&mut reader);
    assert_eq!((end, bytes), (LineEnd::Eof, VALIDA.len() as u64));
}

#[test]
fn malformada_no_arrastra() {
    let texto = format!("{{\"type\":\"assistant\", roto }} resto\n{VALIDA}\n");
    let mut reader = LineReader::new(Cursor::new(texto));
    let (outcome, end, _) = next(&mut reader);
    assert_eq!((outcome, end), (LineOutcome::Malformed, LineEnd::Newline));
    let (outcome, end, _) = next(&mut reader);
    assert_eq!(usage(outcome).counts, counts(1, 2, 3, 4));
    assert_eq!(end, LineEnd::Newline);
}

#[test]
fn duplicado_suma_diferencia() {
    let mut ids = RecentIds::default();
    let first = counts(100, 20, 300, 4000);
    assert_eq!(ids.observe(1, first), (first, true));
    assert_eq!(ids.observe(1, first), (Counts::default(), false));
    let grown = counts(100, 25, 300, 4000);
    assert_eq!(ids.observe(1, grown), (counts(0, 5, 0, 0), false));
}

#[test]
fn ventana_de_64() {
    let mut ids = RecentIds::default();
    let one = counts(1, 1, 1, 1);
    for id in 0..=WINDOW as u64 {
        assert!(ids.observe(id, one).1);
    }
    assert_eq!(ids.entries().count(), WINDOW);
    assert_eq!(ids.observe(0, one), (one, true));
}

#[test]
fn fnv_conocido() {
    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
}
