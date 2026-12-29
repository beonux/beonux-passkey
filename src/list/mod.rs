// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The passkeys of one person.

mod accounts;
mod gone;
mod offered;
mod store;

pub use accounts::Accounts;
pub use store::{Kept, Store};

use crate::cbor::Value;
use crate::ctap::User;
use crate::tpm::Key;
use offered::offered;

/// One passkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passkey {
    /// Its number, by which the website knows it.
    pub id: [u8; 32],
    /// The website it was made for.
    pub website: String,
    /// The account.
    pub user: User,
    /// Its key, which only the TPM of this computer can use.
    pub key: Key,
    /// Whether the website can find it without its number.
    pub discoverable: bool,
    /// When it was made, in seconds since 1970.
    pub made: i64,
}

/// The most passkeys that one person can have.
pub const MOST: usize = 1000;

/// There are [`MOST`] passkeys already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

/// The passkeys of one person, the oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct List {
    passkeys: Vec<Passkey>,
}

impl List {
    /// All passkeys, the oldest first.
    #[must_use]
    pub fn all(&self) -> &[Passkey] {
        &self.passkeys
    }

    /// The passkeys that `website` may use, the newest first. `allow` names
    /// those that will do; when it is empty, every one will that can be found
    /// without its number.
    #[must_use]
    pub fn find(&self, website: &str, allow: &[Vec<u8>]) -> Vec<&Passkey> {
        let wanted = |passkey: &&Passkey| {
            let named = allow.iter().any(|id| *id == passkey.id);
            let same = passkey.website == website;
            offered(same, named, allow.is_empty(), passkey.discoverable)
        };
        self.passkeys.iter().rev().filter(wanted).collect()
    }

    /// Whether `website` has one of the passkeys `ids` here.
    #[must_use]
    pub fn knows(&self, website: &str, ids: &[Vec<u8>]) -> bool {
        !ids.is_empty() && !self.find(website, ids).is_empty()
    }

    /// Adds a passkey. One that can be found without its number takes the
    /// place of the one before it for the same account, as CTAP asks.
    ///
    /// # Errors
    ///
    /// Fails, and changes nothing, when there are [`MOST`] passkeys already.
    pub fn add(&mut self, new: Passkey) -> Result<(), Full> {
        let before = self.passkeys.iter().position(|old| replaces(&new, old));
        if let Some(place) = before {
            self.passkeys.remove(place);
        } else if self.passkeys.len() >= MOST {
            return Err(Full);
        }
        self.passkeys.push(new);
        Ok(())
    }

    /// Removes a passkey, and says whether it was there.
    pub fn remove(&mut self, id: &[u8; 32]) -> bool {
        let before = self.passkeys.len();
        self.passkeys.retain(|passkey| passkey.id != *id);
        self.passkeys.len() < before
    }

    /// The list as it is kept in a file.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let passkeys = self.passkeys.iter().map(value).collect();
        let entries = vec![
            (Value::Number(1), Value::Number(VERSION)),
            (Value::Number(2), Value::List(passkeys)),
        ];
        Value::map(entries).write()
    }

    /// Reads what [`List::write`] wrote. Nothing else is accepted: a file
    /// with a part that is not understood would lose it when it is written
    /// again.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let value = Value::read(bytes).ok()?;
        let Value::List(values) = value.get(&Value::Number(2))? else {
            return None;
        };
        let passkeys = values.iter().map(passkey).collect::<Option<_>>()?;
        let list = Self { passkeys };
        (list.write() == bytes).then_some(list)
    }
}

/// The form of the file. It changes when the form does.
const VERSION: i64 = 1;

const ID: i64 = 1;
const WEBSITE: i64 = 2;
const ACCOUNT: i64 = 3;
const NAME: i64 = 4;
const DISPLAY_NAME: i64 = 5;
const PRIVATE: i64 = 6;
const PUBLIC: i64 = 7;
const DISCOVERABLE: i64 = 8;
const MADE: i64 = 9;

fn replaces(new: &Passkey, old: &Passkey) -> bool {
    let same = new.website == old.website && new.user.id == old.user.id;
    same && new.discoverable && old.discoverable
}

fn value(passkey: &Passkey) -> Value<'_> {
    let user = &passkey.user;
    let mut entries = vec![
        (ID, Value::Bytes(&passkey.id)),
        (WEBSITE, Value::Text(&passkey.website)),
        (ACCOUNT, Value::Bytes(&user.id)),
        (PRIVATE, Value::Bytes(&passkey.key.private)),
        (PUBLIC, Value::Bytes(&passkey.key.public)),
        (DISCOVERABLE, Value::Bool(passkey.discoverable)),
        (MADE, Value::Number(passkey.made)),
    ];
    for (number, name) in [(NAME, &user.name), (DISPLAY_NAME, &user.display_name)] {
        entries.extend(name.as_deref().map(|name| (number, Value::Text(name))));
    }
    let numbered = |(number, value)| (Value::Number(number), value);
    Value::map(entries.into_iter().map(numbered).collect())
}

/// Reads one passkey. A part of the wrong kind counts as missing here: the
/// list is then not written back the same, and [`List::read`] refuses it.
fn passkey(value: &Value<'_>) -> Option<Passkey> {
    let part = |number| value.get(&Value::Number(number));
    Some(Passkey {
        id: bytes(part(ID)).try_into().ok()?,
        website: text(part(WEBSITE)).unwrap_or_default(),
        user: User {
            id: bytes(part(ACCOUNT)),
            name: text(part(NAME)),
            display_name: text(part(DISPLAY_NAME)),
        },
        key: Key {
            private: bytes(part(PRIVATE)),
            public: bytes(part(PUBLIC)),
        },
        discoverable: part(DISCOVERABLE) == Some(&Value::Bool(true)),
        made: number(part(MADE)),
    })
}

fn bytes(value: Option<&Value<'_>>) -> Vec<u8> {
    match value {
        Some(Value::Bytes(bytes)) => bytes.to_vec(),
        _ => Vec::new(),
    }
}

fn text(value: Option<&Value<'_>>) -> Option<String> {
    match value {
        Some(Value::Text(text)) => Some((*text).to_owned()),
        _ => None,
    }
}

fn number(value: Option<&Value<'_>>) -> i64 {
    match value {
        Some(Value::Number(number)) => *number,
        _ => 0,
    }
}
