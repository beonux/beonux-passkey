// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The language of a TPM 2.0, as far as passkeys need it.
//!
//! One key for each passkey is made inside the TPM. What comes out is its
//! public part, and its private part wrapped under a key that stays inside.
//! The TPM also makes every hash and every signature.
//!
//! The numbers come from the TPM 2.0 Library, parts 2 and 3.

mod signature;
mod usable;
pub mod wire;

pub use signature::Signature;

use std::fmt;
use std::io::{self, Read, Write};
use wire::{sized, Reader};

/// Why the TPM gave no answer that can be used.
#[derive(Debug)]
pub enum Error {
    /// The device could not be read or written.
    Device(io::Error),
    /// The TPM said no, with this number.
    Refused(u32),
    /// An answer ends too early.
    Short,
    /// What was asked is longer than a TPM takes.
    Long,
    /// An answer holds something else than what was asked.
    Unexpected,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(why) => write!(out, "The TPM cannot be reached: {why}"),
            Self::Refused(code) => write!(out, "The TPM refused with 0x{code:x}."),
            Self::Short => out.write_str("The answer of the TPM ends too early."),
            Self::Long => out.write_str("This is too long for the TPM."),
            Self::Unexpected => out.write_str("The answer of the TPM is not what was asked."),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(why: io::Error) -> Self {
        Self::Device(why)
    }
}

/// A key as the TPM hands it out. Only the same TPM can use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The private part, wrapped by the TPM.
    pub private: Vec<u8>,
    /// The public part, as the TPM writes it.
    pub public: Vec<u8>,
}

impl Key {
    /// The two coordinates of the public key.
    ///
    /// # Errors
    ///
    /// Fails when the public part is not a signing key on P-256.
    pub fn point(&self) -> Result<([u8; 32], [u8; 32]), Error> {
        let mut public = Reader::new(&self.public);
        if public.take(SIGNING.len())? != SIGNING {
            return Err(Error::Unexpected);
        }
        let point = (coordinate(&mut public)?, coordinate(&mut public)?);
        public.end()?;
        Ok(point)
    }
}

/// The most bytes that one [`Tpm::hash`] takes.
pub const MOST_TO_HASH: usize = 1024;

const LONGEST_ANSWER: usize = 4096;
const HEADER: usize = 10;

const NO_SESSIONS: u16 = 0x8001;
const SESSIONS: u16 = 0x8002;

const CREATE_PRIMARY: u32 = 0x131;
const CREATE: u32 = 0x153;
const LOAD: u32 = 0x157;
const SIGN: u32 = 0x15D;
const FLUSH_CONTEXT: u32 = 0x165;
const HASH: u32 = 0x17D;

const OWNER: [u8; 4] = [0x40, 0, 0, 1];
const NO_HIERARCHY: [u8; 4] = [0x40, 0, 0, 7];

/// The empty password: its length, the name of the password session, no
/// nonce, no attributes, no password.
const EMPTY_PASSWORD: [u8; 13] = [0, 0, 0, 9, 0x40, 0, 0, 9, 0, 0, 0, 0, 0];

/// No password and no data of our own in a new key.
const NOTHING_SECRET: [u8; 6] = [0, 4, 0, 0, 0, 0];
/// No outside data, and no state of the computer that the key depends on.
const NO_CONDITIONS: [u8; 6] = [0; 6];
/// "This hash was not made by the TPM": a ticket without content.
const NO_TICKET: [u8; 8] = [0x80, 0x24, 0x40, 0, 0, 7, 0, 0];

const SHA256: [u8; 2] = [0, 0x0B];
const ECDSA: [u8; 2] = [0, 0x18];
const NONE: [u8; 2] = [0, 0x10];

/// The key that wraps the others: P-256, made again from the seed of the TPM
/// each time, never leaves it, decrypts only for the TPM itself.
const WRAPPING: [u8; 26] = [
    0, 0x23, 0, 0x0B, 0, 3, 4, 0x72, 0, 0, 0, 6, 0, 128, 0, 0x43, 0, 0x10, 0, 3, 0, 0x10, 0, 0, 0,
    0,
];
/// A key that signs, before its two coordinates: P-256, ECDSA with SHA-256,
/// made in the TPM and bound to it.
const SIGNING: [u8; 20] = [
    0, 0x23, 0, 0x0B, 0, 4, 4, 0x72, 0, 0, 0, 0x10, 0, 0x18, 0, 0x0B, 0, 3, 0, 0x10,
];

/// The two coordinates of a key that is still to be made.
const NO_POINT: [u8; 4] = [0; 4];

/// A TPM, or anything that answers like one.
pub struct Tpm {
    device: Box<dyn Device>,
}

/// What a TPM is spoken to through.
trait Device: Read + Write + Send {}

impl<Any: Read + Write + Send> Device for Any {}

impl Tpm {
    /// Speaks to `device`, for example `/dev/tpmrm0` opened to read and write.
    #[must_use]
    pub fn new(device: impl Read + Write + Send + 'static) -> Self {
        let device = Box::new(device);
        Self { device }
    }

    /// Makes a new key that signs.
    ///
    /// # Errors
    ///
    /// Fails when the TPM cannot be reached or refuses.
    pub fn make(&mut self) -> Result<Key, Error> {
        self.with_wrapping_key(|tpm, wrapping| {
            let asked = [
                &NOTHING_SECRET[..],
                &[0, 24],
                &SIGNING,
                &NO_POINT,
                &NO_CONDITIONS,
            ];
            let answer = tpm.ask(CREATE, Some(wrapping), &asked.concat())?;
            let mut answer = parameters(&answer)?;
            let key = Key {
                private: answer.sized()?.to_vec(),
                public: answer.sized()?.to_vec(),
            };
            key.point()?;
            Ok(key)
        })
    }

    /// Signs `digest`, a SHA-256, with `key`.
    ///
    /// # Errors
    ///
    /// Fails when the key was made by another TPM, or when the TPM cannot be
    /// reached or refuses.
    pub fn sign(&mut self, key: &Key, digest: &[u8; 32]) -> Result<Signature, Error> {
        self.with_wrapping_key(|tpm, wrapping| {
            let parts = [sized(&key.private)?, sized(&key.public)?].concat();
            let answer = tpm.ask(LOAD, Some(wrapping), &parts)?;
            let loaded = key_handle(&answer)?;
            let signed = tpm.sign_loaded(loaded, digest);
            tpm.forget(loaded)?;
            signed
        })
    }

    /// The SHA-256 of `bytes`.
    ///
    /// # Errors
    ///
    /// Fails for more than [`MOST_TO_HASH`] bytes, and when the TPM cannot be
    /// reached or refuses.
    pub fn hash(&mut self, bytes: &[u8]) -> Result<[u8; 32], Error> {
        let text = sized(bytes)?;
        if bytes.len() > MOST_TO_HASH {
            return Err(Error::Long);
        }
        let asked = [&text[..], &SHA256, &NO_HIERARCHY].concat();
        let answer = self.ask(HASH, None, &asked)?;
        let digest = Reader::new(&answer).sized()?;
        digest.try_into().map_err(|_| Error::Unexpected)
    }

    fn sign_loaded(&mut self, key: [u8; 4], digest: &[u8; 32]) -> Result<Signature, Error> {
        let asked = [&[0, 32], &digest[..], &NONE, &NO_TICKET].concat();
        let answer = self.ask(SIGN, Some(key), &asked)?;
        let mut answer = parameters(&answer)?;
        if answer.take(4)? != [ECDSA, SHA256].concat() {
            return Err(Error::Unexpected);
        }
        let (r, s) = (coordinate(&mut answer)?, coordinate(&mut answer)?);
        answer.end()?;
        Ok(Signature { r, s })
    }

    /// Makes the wrapping key, runs `step` with it, and takes it out of the
    /// TPM again, also when `step` fails.
    fn with_wrapping_key<Out>(
        &mut self,
        step: impl FnOnce(&mut Self, [u8; 4]) -> Result<Out, Error>,
    ) -> Result<Out, Error> {
        let asked = [&NOTHING_SECRET[..], &[0, 26], &WRAPPING, &NO_CONDITIONS].concat();
        let answer = self.ask(CREATE_PRIMARY, Some(OWNER), &asked)?;
        let wrapping = key_handle(&answer)?;
        let out = step(self, wrapping);
        self.forget(wrapping)?;
        out
    }

    fn forget(&mut self, loaded: [u8; 4]) -> Result<(), Error> {
        self.ask(FLUSH_CONTEXT, None, &loaded).map(drop)
    }

    /// Sends one command. One that uses a key or a hierarchy names it in
    /// `with` and carries the empty password. Answers what follows the header.
    fn ask(
        &mut self,
        command: u32,
        with: Option<[u8; 4]>,
        parameters: &[u8],
    ) -> Result<Vec<u8>, Error> {
        let (tag, rest) = match with {
            Some(handle) => (
                SESSIONS,
                [&handle, &EMPTY_PASSWORD[..], parameters].concat(),
            ),
            None => (NO_SESSIONS, parameters.to_vec()),
        };
        let count = u16::try_from(HEADER + rest.len()).map_err(|_| Error::Long)?;
        let command = [
            &tag.to_be_bytes()[..],
            &u32::from(count).to_be_bytes(),
            &command.to_be_bytes(),
            &rest,
        ];
        self.device.write_all(&command.concat())?;
        let mut answer = vec![0; LONGEST_ANSWER];
        let count = self.device.read(&mut answer)?;
        answer.truncate(count);
        body(&answer)
    }
}

/// What follows the header of an answer that says yes.
fn body(answer: &[u8]) -> Result<Vec<u8>, Error> {
    let mut rest = Reader::new(answer);
    rest.short()?;
    let (said, code) = (rest.long()?, rest.long()?);
    let came = u32::try_from(answer.len()).unwrap_or(u32::MAX);
    if usable::usable(said, came, code) {
        Ok(answer[HEADER..].to_vec())
    } else if said == came {
        Err(Error::Refused(code))
    } else {
        Err(Error::Unexpected)
    }
}

/// The parameters of an answer to a command with a password: their length
/// comes first, and a word about the password follows.
fn parameters(answer: &[u8]) -> Result<Reader<'_>, Error> {
    let mut answer = Reader::new(answer);
    let count = answer.long()?;
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    Ok(Reader::new(answer.take(count)?))
}

/// The name of a key that is loaded in the TPM.
fn key_handle(answer: &[u8]) -> Result<[u8; 4], Error> {
    answer.first_chunk().copied().ok_or(Error::Short)
}

/// A number of 32 bytes; a TPM may leave out the zeros in front.
fn coordinate(from: &mut Reader<'_>) -> Result<[u8; 32], Error> {
    let digits = from.sized()?;
    let zeros = 32_usize
        .checked_sub(digits.len())
        .ok_or(Error::Unexpected)?;
    let mut out = [0; 32];
    out[zeros..].copy_from_slice(digits);
    Ok(out)
}
