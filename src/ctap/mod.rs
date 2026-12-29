// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! CTAP 2.0, what a browser asks of a security key and what comes back.
//!
//! [`Request::read`] reads a message and refuses what is not allowed;
//! [`answer`] writes what is sent back. Neither decides about a person or
//! touches a key: that is the work of the service.

pub mod answer;
mod request;
mod silent;

pub use request::{Made, Request, SignIn, User};

/// Why a request was refused, by its number in CTAP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Refusal {
    /// The command is not known.
    InvalidCommand = 0x01,
    /// A value is not allowed.
    InvalidParameter = 0x02,
    /// A value is of the wrong kind.
    UnexpectedType = 0x11,
    /// The message is not in the form of CTAP.
    InvalidCbor = 0x12,
    /// A value that must be there is not.
    MissingParameter = 0x14,
    /// This computer has a passkey for the account already.
    CredentialExcluded = 0x19,
    /// The website takes no key of the kind that is made here.
    UnsupportedAlgorithm = 0x26,
    /// The person said no.
    OperationDenied = 0x27,
    /// There is no room for more passkeys.
    KeyStoreFull = 0x28,
    /// An option does not belong to this command.
    UnsupportedOption = 0x2B,
    /// An option has a value that is not allowed.
    InvalidOption = 0x2C,
    /// The browser does not want the answer any more.
    Cancelled = 0x2D,
    /// There is no passkey for this website.
    NoCredentials = 0x2E,
    /// The person did not answer in time.
    UserActionTimeout = 0x2F,
    /// The command is not allowed now.
    NotAllowed = 0x30,
    /// Something else went wrong.
    Other = 0x7F,
}

impl Refusal {
    /// The message to send back.
    #[must_use]
    pub fn message(self) -> Vec<u8> {
        vec![self as u8]
    }
}
