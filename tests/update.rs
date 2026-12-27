//! Versiones nuevas: qué se entiende, qué se rechaza y cómo se sustituye el programa.

use burbuja::update::{parse_release, parse_version, sha256, swap};

fn answer(tag: &str, assets: &str) -> Vec<u8> {
    format!(r#"{{"tag_name":"{tag}","name":"x","assets":[{assets}]}}"#).into_bytes()
}

fn asset(name: &str) -> String {
    format!(
        r#"{{"name":"{name}","size":3,"digest":"sha256:00","browser_download_url":"https://x/{name}"}}"#
    )
}

#[test]
fn versiones() {
    assert_eq!(parse_version("v0.1.2"), Some((0, 1, 2)));
    assert_eq!(parse_version("1.20.3"), Some((1, 20, 3)));
    assert!(parse_version("v0.10.0") > parse_version("v0.9.9"));
    for text in ["", "v1", "1.2", "1.2.3.4", "1.2.3-beta", "vv1.2.3", "a.b.c"] {
        assert_eq!(parse_version(text), None, "{text}");
    }
}

#[test]
fn respuesta_de_github() {
    let both = format!("{},{}", asset("burbuja.exe"), asset("burbuja-cli.exe"));
    let release = parse_release(&answer("v0.2.0", &both)).expect("se entiende");
    assert_eq!(release.version, (0, 2, 0));
    assert_eq!(release.app.url, "https://x/burbuja.exe");
    assert!(release.cli.is_some());
    let alone = parse_release(&answer("v0.2.0", &asset("burbuja.exe")));
    assert_eq!(alone.expect("basta el programa").cli, None);
}

#[test]
fn respuesta_rechazada() {
    let without_digest =
        r#"{"name":"burbuja.exe","size":3,"digest":null,"browser_download_url":"https://x"}"#;
    assert_eq!(parse_release(&answer("v0.2.0", without_digest)), None);
    assert_eq!(parse_release(&answer("v0.2.0", &asset("otro.zip"))), None);
    assert_eq!(parse_release(&answer("nueva", &asset("burbuja.exe"))), None);
    assert_eq!(parse_release(b"<html>"), None);
}

#[test]
fn huella() {
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(sha256(b"abc").as_deref(), Some(expected));
}

#[test]
fn sustitucion() {
    let folder = tempfile::tempdir().expect("carpeta");
    let (target, new) = (folder.path().join("a.exe"), folder.path().join("n.exe"));
    std::fs::write(&target, "vieja").expect("escribir");
    std::fs::write(&new, "nueva").expect("escribir");
    swap(&target, &new).expect("sustituir");
    let read = |name: &str| std::fs::read_to_string(folder.path().join(name)).ok();
    assert_eq!(read("a.exe").as_deref(), Some("nueva"));
    assert_eq!(read("a-anterior.exe").as_deref(), Some("vieja"));
    // Sin fichero nuevo, vuelve a quedar el que había.
    assert!(swap(&target, &new).is_err());
    assert_eq!(read("a.exe").as_deref(), Some("nueva"));
}
