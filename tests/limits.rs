//! Texto de `/usage`, sin lanzar Claude Code.

use burbuja::limits::{Limits, parse_usage};

const TEXT: &str = "You are currently using your subscription to power your Claude Code usage

Current session: 52% used · 3h 24m of 5h · resets Dec 24, 1:40am (America/Santiago)
Current week (all models): 17% used · day 1 of 7 · resets Dec 30, 9am (America/Santiago)
";

#[test]
fn lee_los_dos_porcentajes() {
    let limits = Limits {
        session: 52,
        week: 17,
    };
    assert_eq!(parse_usage(TEXT), Some(limits));
}

#[test]
fn texto_desconocido_no_da_cifra() {
    assert_eq!(parse_usage(""), None);
    assert_eq!(parse_usage(&TEXT.replace("Current week", "Semana")), None);
    assert_eq!(parse_usage(&TEXT.replace("52%", "152%")), None);
    assert_eq!(parse_usage(&TEXT.replace("52% used", "poco")), None);
}
