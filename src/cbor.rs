// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! CBOR, the form in which a browser and a security key write messages.
//!
//! CTAP 2 allows one way to write each value: the shortest numbers, the keys
//! of a map in order and each only once, no tags, four levels at most. The
//! reader refuses everything else, so what it accepts is written back byte
//! for byte the same.

/// One value. Texts and bytes point into the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value<'a> {
    /// A whole number.
    Number(i64),
    /// Bytes.
    Bytes(&'a [u8]),
    /// A text.
    Text(&'a str),
    /// Values in a row.
    List(Vec<Value<'a>>),
    /// Values with names, in order.
    Map(Vec<(Value<'a>, Value<'a>)>),
    /// Yes or no.
    Bool(bool),
    /// Nothing, or a number with a fraction, as it was written. CTAP uses
    /// none of them, but an unknown part of a message may.
    Other(&'a [u8]),
}

/// The message is not written as CTAP asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

const MOST_LEVELS: usize = 4;

const NUMBER: u8 = 0;
const BELOW_ZERO: u8 = 1;
const BYTES: u8 = 2;
const TEXT: u8 = 3;
const LIST: u8 = 4;
const MAP: u8 = 5;
const SIMPLE: u8 = 7;

impl<'a> Value<'a> {
    /// Reads the one value that `message` holds.
    ///
    /// # Errors
    ///
    /// Fails when it is not in the form that CTAP asks for, or when more
    /// follows.
    pub fn read(message: &'a [u8]) -> Result<Self, Malformed> {
        let mut reader = Reader { rest: message };
        let value = reader.value(0)?;
        if reader.rest.is_empty() {
            Ok(value)
        } else {
            Err(Malformed)
        }
    }

    /// A map, with its keys put in order.
    #[must_use]
    pub fn map(mut entries: Vec<(Self, Self)>) -> Self {
        entries.sort_by_cached_key(|(key, _)| key.write());
        Self::Map(entries)
    }

    /// The bytes of the message.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write_to(&mut out);
        out
    }

    fn write_to(&self, out: &mut Vec<u8>) {
        match self {
            Self::Number(number) => signed_head(out, *number),
            Self::Bytes(bytes) => {
                head(out, BYTES, bytes.len() as u64);
                out.extend(*bytes);
            }
            Self::Text(text) => {
                head(out, TEXT, text.len() as u64);
                out.extend(text.as_bytes());
            }
            Self::List(values) => {
                head(out, LIST, values.len() as u64);
                write_all(out, values);
            }
            Self::Map(entries) => {
                head(out, MAP, entries.len() as u64);
                write_all(out, entries.iter().flat_map(|(key, value)| [key, value]));
            }
            Self::Bool(yes) => out.push(0xF4 + u8::from(*yes)),
            Self::Other(bytes) => out.extend(*bytes),
        }
    }

    /// The value called `key` in a map.
    #[must_use]
    pub fn get(&self, key: &Value<'_>) -> Option<&Self> {
        let Self::Map(entries) = self else {
            return None;
        };
        let found = entries.iter().find(|(name, _)| name == key)?;
        Some(&found.1)
    }
}

fn write_all<'v, 'a: 'v>(out: &mut Vec<u8>, values: impl IntoIterator<Item = &'v Value<'a>>) {
    for value in values {
        value.write_to(out);
    }
}

/// Below zero, CBOR counts from -1: the bits are turned round.
fn signed_head(out: &mut Vec<u8>, number: i64) {
    if number < 0 {
        head(out, BELOW_ZERO, !number.cast_unsigned());
    } else {
        head(out, NUMBER, number.cast_unsigned());
    }
}

/// Writes the kind and the number after it, in as few bytes as possible.
fn head(out: &mut Vec<u8>, kind: u8, number: u64) {
    let bytes = number.to_be_bytes();
    let (code, count) = match number {
        0..=23 => (bytes[7], 0),
        24..=0xFF => (24, 1),
        0x100..=0xFFFF => (25, 2),
        0x1_0000..=0xFFFF_FFFF => (26, 4),
        _ => (27, 8),
    };
    out.push(kind << 5 | code);
    out.extend(&bytes[8 - count..]);
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: u64) -> Result<&'a [u8], Malformed> {
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        let (taken, rest) = self.rest.split_at_checked(count).ok_or(Malformed)?;
        self.rest = rest;
        Ok(taken)
    }

    fn value(&mut self, level: usize) -> Result<Value<'a>, Malformed> {
        let before = self.rest;
        let first = self.take(1)?[0];
        let (kind, code) = (first >> 5, first & 31);
        if kind == SIMPLE {
            return self.simple(before, code);
        }
        let number = self.number(code)?;
        self.content(kind, number, level)
    }

    /// What follows the kind and its number.
    fn content(&mut self, kind: u8, number: u64, level: usize) -> Result<Value<'a>, Malformed> {
        match kind {
            NUMBER => signed(number, 0),
            BELOW_ZERO => signed(number, -1),
            BYTES => self.take(number).map(Value::Bytes),
            TEXT => self.text(number),
            LIST => self.list(number, deeper(level)?),
            MAP => self.map(number, deeper(level)?),
            _ => Err(Malformed),
        }
    }

    /// The number after the kind; a longer form than needed is refused.
    fn number(&mut self, code: u8) -> Result<u64, Malformed> {
        let (count, least) = match code {
            0..=23 => return Ok(u64::from(code)),
            24 => (1, 24),
            25 => (2, 0x100),
            26 => (4, 0x1_0000),
            27 => (8, 0x1_0000_0000),
            _ => return Err(Malformed),
        };
        let bytes = self.take(count)?;
        let number = bytes
            .iter()
            .fold(0, |sum, byte| sum << 8 | u64::from(*byte));
        if number < least {
            return Err(Malformed);
        }
        Ok(number)
    }

    fn text(&mut self, count: u64) -> Result<Value<'a>, Malformed> {
        let text = std::str::from_utf8(self.take(count)?);
        text.map(Value::Text).map_err(|_| Malformed)
    }

    /// `before` begins at this value, so that it can be kept as written.
    fn simple(&mut self, before: &'a [u8], code: u8) -> Result<Value<'a>, Malformed> {
        let count = match code {
            20 | 21 => return Ok(Value::Bool(code == 21)),
            22 => 0,
            25 => 2,
            26 => 4,
            27 => 8,
            _ => return Err(Malformed),
        };
        let after = self.take(count)?;
        Ok(Value::Other(&before[..=after.len()]))
    }

    fn list(&mut self, count: u64, level: usize) -> Result<Value<'a>, Malformed> {
        let mut values = Vec::new();
        for _ in 0..count {
            values.push(self.value(level)?);
        }
        Ok(Value::List(values))
    }

    fn map(&mut self, count: u64, level: usize) -> Result<Value<'a>, Malformed> {
        let mut entries = Vec::new();
        let mut last: &[u8] = &[];
        for _ in 0..count {
            let before = self.rest;
            let key = self.value(level)?;
            let written = &before[..before.len() - self.rest.len()];
            if written <= last {
                return Err(Malformed);
            }
            last = written;
            entries.push((key, self.value(level)?));
        }
        Ok(Value::Map(entries))
    }
}

/// The level inside a list or a map at `level`.
fn deeper(level: usize) -> Result<usize, Malformed> {
    if level < MOST_LEVELS {
        Ok(level + 1)
    } else {
        Err(Malformed)
    }
}

/// The number itself for `turn` 0, and with all bits turned round for -1.
fn signed<'a>(number: u64, turn: i64) -> Result<Value<'a>, Malformed> {
    let number = i64::try_from(number).map_err(|_| Malformed)?;
    Ok(Value::Number(number ^ turn))
}
