// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What is sent back to a browser.

use super::request::{ES256, KIND};
use super::User;
use crate::cbor::Value;
use crate::hid::LONGEST;

/// The number of this program among all kinds of security keys. It was drawn
/// at random once and never changes.
pub const AAGUID: [u8; 16] = [
    0x29, 0x12, 0x7B, 0xE5, 0x47, 0x9F, 0x4E, 0x3B, 0x87, 0x91, 0xF7, 0xC1, 0x94, 0x9D, 0x35, 0x04,
];

const FINE: u8 = 0;

/// The person was there.
const PRESENT: u8 = 0x01;
/// The person gave the password or the fingerprint.
const VERIFIED: u8 = 0x04;
/// A new key follows.
const NEW_KEY: u8 = 0x40;

/// Whether the person was asked. There is nothing between the two: a click
/// alone is never proof of who it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Person {
    /// The password or the fingerprint was right.
    Verified,
    /// The person was not asked. Websites refuse this answer.
    NotAsked,
}

impl Person {
    const fn flags(self) -> u8 {
        match self {
            Self::Verified => PRESENT | VERIFIED,
            Self::NotAsked => 0,
        }
    }
}

/// A new passkey, as the website will keep it.
#[derive(Debug, Clone, Copy)]
pub struct NewKey<'a> {
    /// The number of the passkey.
    pub id: &'a [u8; 32],
    /// Its public key.
    pub point: &'a ([u8; 32], [u8; 32]),
}

/// What a signature for a sign-in covers, before the data of the browser.
///
/// The counter of signatures stays 0, which means that there is none.
#[must_use]
pub fn signed_in(website: &[u8; 32], person: Person) -> Vec<u8> {
    [&website[..], &[person.flags()], &[0; 4]].concat()
}

/// What the signature for a new passkey covers, before the data of the
/// browser. The person was always asked.
#[must_use]
pub fn made(website: &[u8; 32], key: NewKey<'_>) -> Vec<u8> {
    let (x, y) = key.point;
    let number = Value::Number;
    let point = Value::map(vec![
        (number(1), number(2)),
        (number(3), number(ES256)),
        (number(-1), number(1)),
        (number(-2), Value::Bytes(x)),
        (number(-3), Value::Bytes(y)),
    ]);
    [
        &website[..],
        &[PRESENT | VERIFIED | NEW_KEY],
        &[0; 4],
        &AAGUID,
        &[0, 32],
        key.id,
        &point.write(),
    ]
    .concat()
}

/// The answer to "make a passkey": `data` from [`made`], and the signature of
/// the new key itself.
#[must_use]
pub fn make(data: &[u8], signature: &[u8]) -> Vec<u8> {
    let proof = Value::map(vec![
        (Value::Text("alg"), Value::Number(ES256)),
        (Value::Text("sig"), Value::Bytes(signature)),
    ]);
    fine(vec![
        (1, Value::Text("packed")),
        (2, Value::Bytes(data)),
        (3, proof),
    ])
}

/// One account of a sign-in.
#[derive(Debug, Clone, Copy)]
pub struct Account<'a> {
    /// The number of the passkey.
    pub id: &'a [u8],
    /// The account, for a passkey that is found without its number.
    pub user: Option<&'a User>,
    /// How many accounts there are, in the first answer of several.
    pub count: Option<u32>,
}

/// The answer to "sign in": `data` from [`signed_in`], and the signature.
///
/// The names of the account are sent only when the person was asked; the
/// browser shows them when there are several.
#[must_use]
pub fn sign_in(account: Account<'_>, person: Person, data: &[u8], signature: &[u8]) -> Vec<u8> {
    let passkey = Value::map(vec![
        (Value::Text("id"), Value::Bytes(account.id)),
        (Value::Text("type"), Value::Text(KIND)),
    ]);
    let mut out = vec![
        (1, passkey),
        (2, Value::Bytes(data)),
        (3, Value::Bytes(signature)),
    ];
    if let Some(user) = account.user {
        out.push((4, names(user, person)));
    }
    if let Some(count) = account.count {
        out.push((5, Value::Number(i64::from(count))));
    }
    fine(out)
}

fn names(user: &User, person: Person) -> Value<'_> {
    let mut out = vec![(Value::Text("id"), Value::Bytes(&user.id))];
    if person == Person::Verified {
        let names = [("name", &user.name), ("displayName", &user.display_name)];
        for (key, name) in names {
            let name = name.as_deref().map(Value::Text);
            out.extend(name.map(|name| (Value::Text(key), name)));
        }
    }
    Value::map(out)
}

/// The answer to "what can you do".
#[must_use]
pub fn about() -> Vec<u8> {
    let yes = |name| (Value::Text(name), Value::Bool(true));
    fine(vec![
        (1, Value::List(vec![Value::Text("FIDO_2_0")])),
        (3, Value::Bytes(&AAGUID)),
        (4, Value::map(vec![yes("rk"), yes("up"), yes("uv")])),
        (5, Value::Number(LONGEST as i64)),
    ])
}

fn fine(values: Vec<(i64, Value<'_>)>) -> Vec<u8> {
    let entry = |(number, value)| (Value::Number(number), value);
    let map = Value::map(values.into_iter().map(entry).collect());
    [&[FINE][..], &map.write()].concat()
}
