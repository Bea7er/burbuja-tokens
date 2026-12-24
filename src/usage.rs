//! Interpretación de una línea del registro. Serde ignora sin guardar toda clave no declarada.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read};
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::calendar::parse_rfc3339_ms;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub input: u64,
    pub output: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
}

impl Counts {
    /// Cifra principal. La lectura de caché queda fuera a propósito.
    pub fn headline(&self) -> u64 {
        self.input + self.output + self.cache_creation
    }

    pub fn accumulate(&mut self, other: &Counts) {
        self.input += other.input;
        self.output += other.output;
        self.cache_creation += other.cache_creation;
        self.cache_read += other.cache_read;
    }

    /// Diferencia positiva, campo a campo.
    pub fn increase_over(&self, previous: &Counts) -> Counts {
        Counts {
            input: self.input.saturating_sub(previous.input),
            output: self.output.saturating_sub(previous.output),
            cache_creation: self.cache_creation.saturating_sub(previous.cache_creation),
            cache_read: self.cache_read.saturating_sub(previous.cache_read),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageRecord {
    pub id_hash: u64,
    pub unix_ms: i64,
    pub counts: Counts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineOutcome {
    Usage(UsageRecord),
    Ignored,
    Unrecognized,
    Malformed,
}

/// Campo que se lee. Un tipo inesperado no invalida la línea: se consume y queda como `Other`.
/// Así la decisión se toma al final, con `type` ya conocido, venga en el orden que venga.
#[derive(Default)]
enum Field<T> {
    /// Ausente o `null`.
    #[default]
    Absent,
    Value(T),
    Other,
}

impl<T> Field<T> {
    fn value(self) -> Option<T> {
        match self {
            Field::Value(value) => Some(value),
            Field::Absent | Field::Other => None,
        }
    }
}

/// Qué forma JSON acepta cada tipo; todo lo demás es `Other`.
trait Expected: Sized {
    fn from_text(_text: &str) -> Field<Self> {
        Field::Other
    }

    fn from_number(_number: u64) -> Field<Self> {
        Field::Other
    }

    fn from_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<Field<Self>, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Field::Other)
    }
}

impl Expected for String {
    fn from_text(text: &str) -> Field<Self> {
        Field::Value(text.to_owned())
    }
}

impl Expected for u64 {
    fn from_number(number: u64) -> Field<Self> {
        Field::Value(number)
    }
}

struct FieldVisitor<T>(PhantomData<T>);

impl<'de, T: Expected> Visitor<'de> for FieldVisitor<T> {
    type Value = Field<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("cualquier valor JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(Field::Absent)
    }

    fn visit_bool<E: Error>(self, _value: bool) -> Result<Self::Value, E> {
        Ok(Field::Other)
    }

    fn visit_i64<E: Error>(self, _value: i64) -> Result<Self::Value, E> {
        Ok(Field::Other) // serde_json solo lo usa con negativos
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(T::from_number(value))
    }

    fn visit_f64<E: Error>(self, _value: f64) -> Result<Self::Value, E> {
        Ok(Field::Other)
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(T::from_text(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Field::Other)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        T::from_map(map)
    }
}

impl<'de, T: Expected> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(FieldVisitor(PhantomData))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawLine {
    #[serde(rename = "type")]
    kind: Field<String>,
    timestamp: Field<String>,
    message: Field<RawMessage>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawMessage {
    id: Field<String>,
    model: Field<String>,
    usage: Field<RawUsage>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawUsage {
    input_tokens: Field<u64>,
    output_tokens: Field<u64>,
    cache_creation_input_tokens: Field<u64>,
    cache_read_input_tokens: Field<u64>,
}

impl Expected for RawLine {
    fn from_map<'de, A: MapAccess<'de>>(map: A) -> Result<Field<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(map)).map(Field::Value)
    }
}

impl Expected for RawMessage {
    fn from_map<'de, A: MapAccess<'de>>(map: A) -> Result<Field<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(map)).map(Field::Value)
    }
}

impl Expected for RawUsage {
    fn from_map<'de, A: MapAccess<'de>>(map: A) -> Result<Field<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(map)).map(Field::Value)
    }
}

/// Lee un único valor JSON hasta el final del lector. Solo devuelve `Err` por fallos de E/S.
pub fn parse_line<R: Read>(reader: R) -> io::Result<LineOutcome> {
    let mut json = serde_json::Deserializer::from_reader(reader);
    let parsed = Field::<RawLine>::deserialize(&mut json).and_then(|raw| json.end().map(|()| raw));
    match parsed {
        Ok(Field::Value(raw)) => Ok(classify(raw)),
        Ok(Field::Absent | Field::Other) => Ok(LineOutcome::Ignored),
        Err(error) if error.is_io() => Err(error.into()),
        Err(_) => Ok(LineOutcome::Malformed),
    }
}

fn classify(raw: RawLine) -> LineOutcome {
    if raw.kind.value().as_deref() != Some("assistant") {
        return LineOutcome::Ignored;
    }
    let Field::Value(message) = raw.message else {
        return LineOutcome::Unrecognized;
    };
    if matches!(&message.model, Field::Value(model) if model == "<synthetic>") {
        return LineOutcome::Ignored;
    }
    record(raw.timestamp, message).map_or(LineOutcome::Unrecognized, LineOutcome::Usage)
}

fn record(timestamp: Field<String>, message: RawMessage) -> Option<UsageRecord> {
    let usage = message.usage.value()?;
    Some(UsageRecord {
        id_hash: fnv1a64(message.id.value()?.as_bytes()),
        unix_ms: parse_rfc3339_ms(&timestamp.value()?)?,
        counts: Counts {
            input: usage.input_tokens.value()?,
            output: usage.output_tokens.value()?,
            cache_creation: zero_if_absent(usage.cache_creation_input_tokens)?,
            cache_read: zero_if_absent(usage.cache_read_input_tokens)?,
        },
    })
}

/// Ausente vale 0; presente con otro tipo es formato desconocido, no un 0 inventado.
fn zero_if_absent(field: Field<u64>) -> Option<u64> {
    match field {
        Field::Absent => Some(0),
        Field::Value(value) => Some(value),
        Field::Other => None,
    }
}

/// Ids recordados por fichero.
pub const WINDOW: usize = 64;

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Ventana acotada de ids ya contados en un fichero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentIds {
    entries: VecDeque<(u64, Counts)>,
}

impl RecentIds {
    pub fn from_entries(entries: impl IntoIterator<Item = (u64, Counts)>) -> Self {
        let mut entries: VecDeque<_> = entries.into_iter().collect();
        while entries.len() > WINDOW {
            entries.pop_front();
        }
        Self { entries }
    }

    /// Del más antiguo al más nuevo.
    pub fn entries(&self) -> impl Iterator<Item = &(u64, Counts)> {
        self.entries.iter()
    }

    /// Registra una aparición. Devuelve lo que hay que sumar y si el id es nuevo.
    pub fn observe(&mut self, id: u64, counts: Counts) -> (Counts, bool) {
        let known = self.entries.iter_mut().rev().find(|(seen, _)| *seen == id);
        if let Some((_, best)) = known {
            let extra = counts.increase_over(best);
            best.accumulate(&extra);
            return (extra, false);
        }
        if self.entries.len() == WINDOW {
            self.entries.pop_front();
        }
        self.entries.push_back((id, counts));
        (counts, true)
    }
}
