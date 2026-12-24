//! Cifras cortas en español. Solo aritmética entera, redondeo al más cercano.

pub fn format_tokens(value: u64) -> String {
    match value {
        0..=999 => value.to_string(),
        1_000..=999_499 => format!("{} k", (value + 500) / 1_000),
        999_500..=99_949_999 => tenths((value + 50_000) / 100_000, "M"),
        99_950_000..=999_499_999 => format!("{} M", (value + 500_000) / 1_000_000),
        _ => tenths(value.saturating_add(50_000_000) / 100_000_000, "mil M"),
    }
}

fn tenths(value: u64, unit: &str) -> String {
    format!("{},{} {unit}", value / 10, value % 10)
}
