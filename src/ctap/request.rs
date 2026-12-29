// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What a browser asks for.

use super::silent::silent;
use super::Refusal;
use crate::cbor::Value;

/// The account that a passkey belongs to, in the words of the website.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    /// The number of the account, which says nothing to a person.
    pub id: Vec<u8>,
    /// For example an address, 64 bytes at most.
    pub name: Option<String>,
    /// The name of the person, 64 bytes at most.
    pub display_name: Option<String>,
}

/// "Make a passkey."
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// What the signature must cover, a SHA-256 made by the browser.
    pub client_data: [u8; 32],
    /// The name of the website.
    pub website: String,
    /// The account.
    pub user: User,
    /// Passkeys that the account has. One of them here means: refuse.
    pub exclude: Vec<Vec<u8>>,
    /// Whether the website wants to find the passkey without its number.
    pub discoverable: bool,
}

/// "Sign in with a passkey."
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIn {
    /// What the signature must cover, a SHA-256 made by the browser.
    pub client_data: [u8; 32],
    /// The name of the website.
    pub website: String,
    /// The passkeys that will do; none means any for this website.
    pub allow: Vec<Vec<u8>>,
    /// The browser only looks whether a passkey is there. The person is not
    /// asked, and the answer says so: no website accepts it.
    pub silent: bool,
}

/// One message of a browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Make a passkey.
    Make(Made),
    /// Sign in.
    SignIn(SignIn),
    /// Say what you can do.
    About,
    /// The next account of the last sign-in.
    Next,
}

const MAKE: u8 = 0x01;
const SIGN_IN: u8 = 0x02;
const ABOUT: u8 = 0x04;
const RESET: u8 = 0x07;
const NEXT: u8 = 0x08;

/// ECDSA on P-256 with SHA-256, the only kind of key that is made here.
pub(super) const ES256: i64 = -7;
pub(super) const KIND: &str = "public-key";

const LONGEST_NAME: usize = 64;
const LONGEST_WEBSITE: usize = 253;

impl Request {
    /// Reads a message.
    ///
    /// # Errors
    ///
    /// Says why the message is refused. "Erase everything" is always
    /// refused: passkeys are removed in System Settings.
    pub fn read(message: &[u8]) -> Result<Self, Refusal> {
        let (command, rest) = message.split_first().ok_or(Refusal::InvalidCommand)?;
        match *command {
            MAKE => make(&Asked::read(rest)?).map(Self::Make),
            SIGN_IN => sign_in(&Asked::read(rest)?).map(Self::SignIn),
            ABOUT => Ok(Self::About),
            NEXT => Ok(Self::Next),
            RESET => Err(Refusal::NotAllowed),
            _ => Err(Refusal::InvalidCommand),
        }
    }
}

fn make(asked: &Asked<'_>) -> Result<Made, Refusal> {
    let client_data = client_data(asked.need(1)?)?;
    let (website, user) = account(asked.need(2)?, asked.need(3)?)?;
    kinds_of_key(asked.need(4)?)?;
    let discoverable = conditions(asked)?;
    Ok(Made {
        client_data,
        website,
        user,
        discoverable,
        exclude: passkeys(asked.get(5))?,
    })
}

/// How the website wants the new passkey.
fn conditions(asked: &Asked<'_>) -> Result<bool, Refusal> {
    no_token(asked, 8, 9)?;
    Options::read(asked.get(7))?.for_new_passkey()
}

fn account(site: &Value<'_>, person: &Value<'_>) -> Result<(String, User), Refusal> {
    Ok((website(needed(site, "id")?)?, user(person)?))
}

fn sign_in(asked: &Asked<'_>) -> Result<SignIn, Refusal> {
    let website = website(asked.need(1)?)?;
    let client_data = client_data(asked.need(2)?)?;
    no_token(asked, 6, 7)?;
    Ok(SignIn {
        client_data,
        website,
        silent: Options::read(asked.get(5))?.silent_sign_in()?,
        allow: passkeys(asked.get(3))?,
    })
}

/// What a browser can say yes or no to: that the website finds the passkey
/// without its number, that the person is there, and who it is.
#[derive(Default)]
struct Options {
    discoverable: Option<bool>,
    present: Option<bool>,
    verified: Option<bool>,
}

impl Options {
    fn read(options: Option<&Value<'_>>) -> Result<Self, Refusal> {
        let Some(options) = options else {
            return Ok(Self::default());
        };
        Ok(Self {
            discoverable: yes_or_no(options, "rk")?,
            present: yes_or_no(options, "up")?,
            verified: yes_or_no(options, "uv")?,
        })
    }

    fn for_new_passkey(&self) -> Result<bool, Refusal> {
        if self.present == Some(false) {
            return Err(Refusal::InvalidOption);
        }
        Ok(self.discoverable == Some(true))
    }

    /// Who asks for a check of the person gets one, whatever "up" says.
    fn silent_sign_in(&self) -> Result<bool, Refusal> {
        if self.discoverable.is_some() {
            return Err(Refusal::UnsupportedOption);
        }
        let present = self.present != Some(false);
        Ok(silent(present, self.verified == Some(true)))
    }
}

/// The numbered values of a message.
struct Asked<'a>(Value<'a>);

impl<'a> Asked<'a> {
    fn read(message: &'a [u8]) -> Result<Self, Refusal> {
        match Value::read(message) {
            Ok(map @ Value::Map(_)) => Ok(Self(map)),
            Ok(_) => Err(Refusal::UnexpectedType),
            Err(_) => Err(Refusal::InvalidCbor),
        }
    }

    fn get(&self, number: i64) -> Option<&Value<'a>> {
        self.0.get(&Value::Number(number))
    }

    fn need(&self, number: i64) -> Result<&Value<'a>, Refusal> {
        self.get(number).ok_or(Refusal::MissingParameter)
    }
}

/// The value called `name`; an error when `value` is no map.
fn member<'v, 'a>(value: &'v Value<'a>, name: &str) -> Result<Option<&'v Value<'a>>, Refusal> {
    if matches!(value, Value::Map(_)) {
        Ok(value.get(&Value::Text(name)))
    } else {
        Err(Refusal::UnexpectedType)
    }
}

fn needed<'v, 'a>(value: &'v Value<'a>, name: &str) -> Result<&'v Value<'a>, Refusal> {
    member(value, name)?.ok_or(Refusal::MissingParameter)
}

fn bytes<'a>(value: &Value<'a>) -> Result<&'a [u8], Refusal> {
    match value {
        Value::Bytes(bytes) => Ok(bytes),
        _ => Err(Refusal::UnexpectedType),
    }
}

fn text<'a>(value: &Value<'a>) -> Result<&'a str, Refusal> {
    match value {
        Value::Text(text) => Ok(text),
        _ => Err(Refusal::UnexpectedType),
    }
}

fn list<'v, 'a>(value: &'v Value<'a>) -> Result<&'v [Value<'a>], Refusal> {
    match value {
        Value::List(values) => Ok(values),
        _ => Err(Refusal::UnexpectedType),
    }
}

fn client_data(value: &Value<'_>) -> Result<[u8; 32], Refusal> {
    let bytes = bytes(value)?.try_into();
    bytes.map_err(|_| Refusal::InvalidParameter)
}

/// The name of a website as browsers write it: small letters, digits, dots
/// and dashes. Nothing else may reach the window that asks the person.
fn website(value: &Value<'_>) -> Result<String, Refusal> {
    let name = text(value)?;
    let right = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-');
    if name.is_empty() || name.len() > LONGEST_WEBSITE || !name.bytes().all(right) {
        return Err(Refusal::InvalidParameter);
    }
    Ok(name.to_owned())
}

fn user(value: &Value<'_>) -> Result<User, Refusal> {
    let id = bytes(needed(value, "id")?)?;
    if id.len() > LONGEST_NAME {
        return Err(Refusal::InvalidParameter);
    }
    let name = |key| {
        let name = value.get(&Value::Text(key)).map(text).transpose();
        name.map(|name| name.map(shortened))
    };
    Ok(User {
        id: id.to_vec(),
        name: name("name")?,
        display_name: name("displayName")?,
    })
}

/// The beginning of a name, without a letter cut in two.
fn shortened(name: &str) -> String {
    let ends = name
        .char_indices()
        .map(|(at, letter)| at + letter.len_utf8());
    let end = ends.take_while(|end| *end <= LONGEST_NAME).last();
    name[..end.unwrap_or(0)].to_owned()
}

/// Checks that the website takes ES256, and that its whole list is right.
fn kinds_of_key(value: &Value<'_>) -> Result<(), Refusal> {
    let kinds: Result<Vec<bool>, _> = list(value)?.iter().map(is_es256).collect();
    if kinds?.contains(&true) {
        Ok(())
    } else {
        Err(Refusal::UnsupportedAlgorithm)
    }
}

fn is_es256(kind: &Value<'_>) -> Result<bool, Refusal> {
    let name = text(needed(kind, "type")?)?;
    match needed(kind, "alg")? {
        Value::Number(number) => Ok(*number == ES256 && name == KIND),
        _ => Err(Refusal::UnexpectedType),
    }
}

/// The numbers of the passkeys in a list. One of an unknown kind is left out.
fn passkeys(value: Option<&Value<'_>>) -> Result<Vec<Vec<u8>>, Refusal> {
    let mut out = Vec::new();
    for passkey in value.map(list).transpose()?.unwrap_or_default() {
        let id = bytes(needed(passkey, "id")?)?;
        if text(needed(passkey, "type")?)? == KIND {
            out.push(id.to_vec());
        }
    }
    Ok(out)
}

fn yes_or_no(options: &Value<'_>, name: &str) -> Result<Option<bool>, Refusal> {
    match member(options, name)? {
        None => Ok(None),
        Some(Value::Bool(yes)) => Ok(Some(*yes)),
        Some(_) => Err(Refusal::UnexpectedType),
    }
}

/// A PIN token, at `token`, needs the version of its protocol at `protocol`,
/// and none is supported: the person is checked by the computer itself.
fn no_token(asked: &Asked<'_>, token: i64, protocol: i64) -> Result<(), Refusal> {
    match (asked.get(token), asked.get(protocol)) {
        (None, _) => Ok(()),
        (Some(_), None) => Err(Refusal::MissingParameter),
        (Some(_), Some(_)) => Err(Refusal::InvalidParameter),
    }
}
