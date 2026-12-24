//! Fechas sin dependencias: calendario civil gregoriano y RFC 3339.
//! Día local a través de `UtcOffset`; Win32 solo aparece en la zona de Windows.

use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTime,
};

pub const DAY_MS: i64 = 86_400_000;

/// Días desde 1970-01-01.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Inversa de `days_from_civil`: (año, mes, día).
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `AAAA-MM-DDTHH:MM:SS[.fracción](Z|±HH:MM)` a milisegundos Unix. `None` si no cumple.
pub fn parse_rfc3339_ms(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let punctuation = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if !text.is_ascii() || bytes.len() < 20 {
        return None;
    }
    if punctuation.iter().any(|(at, mark)| bytes[*at] != *mark) {
        return None;
    }
    let (year, month, day) = (
        digits(&text[0..4])?,
        digits(&text[5..7])?,
        digits(&text[8..10])?,
    );
    let hour = digits(&text[11..13])?;
    let minute = digits(&text[14..16])?;
    let second = digits(&text[17..19])?;
    let days = days_from_civil(year, month, day);
    if civil_from_days(days) != (year, month, day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut rest = &text[19..];
    let mut millis = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let length = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 {
            return None;
        }
        let padded = format!("{:0<3}", &fraction[..length.min(3)]);
        millis = digits(&padded)?;
        rest = &fraction[length..];
    }
    let offset_minutes = parse_offset(rest)?;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset_minutes * 60;
    Some(seconds * 1_000 + millis)
}

fn parse_offset(text: &str) -> Option<i64> {
    if text == "Z" {
        return Some(0);
    }
    if text.len() != 6 || &text[3..4] != ":" {
        return None;
    }
    let sign = match &text[0..1] {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    Some(sign * (digits(&text[1..3])? * 60 + digits(&text[4..6])?))
}

fn digits(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Días locales desde 1970-01-01.
pub type LocalDay = i64;

/// Desfase respecto a UTC en un instante dado, en minutos (Madrid en invierno: 60).
pub trait UtcOffset {
    fn offset_minutes(&self, unix_ms: i64) -> i64;
}

pub struct FixedOffset(pub i64);

impl UtcOffset for FixedOffset {
    fn offset_minutes(&self, _unix_ms: i64) -> i64 {
        self.0
    }
}

/// Zona de Windows, con el horario de verano que correspondía a cada instante.
pub struct WindowsLocal;

impl UtcOffset for WindowsLocal {
    fn offset_minutes(&self, unix_ms: i64) -> i64 {
        let utc = to_system_time(unix_ms);
        let mut local = to_system_time(0);
        // SAFETY: ambos punteros son válidos durante la llamada; null = zona actual.
        let ok = unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) };
        if ok == 0 {
            return 0;
        }
        (from_system_time(&local) - from_system_time(&utc)) / 60_000
    }
}

pub fn local_day(unix_ms: i64, offset: &dyn UtcOffset) -> LocalDay {
    (unix_ms + offset.offset_minutes(unix_ms) * 60_000).div_euclid(DAY_MS)
}

/// Instante UTC de la próxima medianoche local. Se corrige una vez por si cambia el desfase.
pub fn next_local_midnight_ms(now_ms: i64, offset: &dyn UtcOffset) -> i64 {
    let midnight = (local_day(now_ms, offset) + 1) * DAY_MS;
    let guess = midnight - offset.offset_minutes(now_ms) * 60_000;
    midnight - offset.offset_minutes(guess) * 60_000
}

fn to_system_time(unix_ms: i64) -> SYSTEMTIME {
    let days = unix_ms.div_euclid(DAY_MS);
    let ms = unix_ms.rem_euclid(DAY_MS);
    let (year, month, day) = civil_from_days(days);
    SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDayOfWeek: (days + 4).rem_euclid(7) as u16,
        wDay: day as u16,
        wHour: (ms / 3_600_000) as u16,
        wMinute: (ms / 60_000 % 60) as u16,
        wSecond: (ms / 1_000 % 60) as u16,
        wMilliseconds: (ms % 1_000) as u16,
    }
}

fn from_system_time(value: &SYSTEMTIME) -> i64 {
    let days = days_from_civil(
        i64::from(value.wYear),
        i64::from(value.wMonth),
        i64::from(value.wDay),
    );
    let minutes = i64::from(value.wHour) * 60 + i64::from(value.wMinute);
    let seconds = minutes * 60 + i64::from(value.wSecond);
    days * DAY_MS + seconds * 1_000 + i64::from(value.wMilliseconds)
}

/// "AAAA-MM-DD".
pub fn format_day(day: LocalDay) -> String {
    let (year, month, day) = civil_from_days(day);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Inversa estricta de `format_day`.
pub fn parse_day(text: &str) -> Option<LocalDay> {
    let bytes = text.as_bytes();
    if !text.is_ascii() || bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let date = (
        digits(&text[0..4])?,
        digits(&text[5..7])?,
        digits(&text[8..10])?,
    );
    let days = days_from_civil(date.0, date.1, date.2);
    (civil_from_days(days) == date).then_some(days)
}

/// Hora local "HH:MM".
pub fn format_hh_mm(unix_ms: i64, offset: &dyn UtcOffset) -> String {
    let local = unix_ms + offset.offset_minutes(unix_ms) * 60_000;
    let minutes = local.rem_euclid(DAY_MS) / 60_000;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Hora del sistema en milisegundos Unix.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

/// Huella de la zona de Windows; cambia si la usuaria cambia de zona o de reglas.
pub fn timezone_key() -> String {
    let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: el puntero es válido durante la llamada.
    unsafe { GetDynamicTimeZoneInformation(&mut info) };
    let name = info.TimeZoneKeyName;
    let length = name
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(name.len());
    format!(
        "{}|{}|{}|{}",
        String::from_utf16_lossy(&name[..length]),
        info.Bias,
        info.StandardBias,
        info.DaylightBias
    )
}
