// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Passkeys kept on the computer, in its security chip.
//!
//! `docs/ARCHITECTURE.md` says how the parts work together: the language of the TPM
//! and of the browser, the list of passkeys, the question to the person, and
//! the service that joins them.
//!
//! ```no_run
//! use beonux_passkey::tpm::{Error, Tpm};
//!
//! fn sign(text: &[u8]) -> Result<Vec<u8>, Error> {
//!     let device = std::fs::File::options().read(true).write(true).open("/dev/tpmrm0")?;
//!     let mut tpm = Tpm::new(device);
//!     let key = tpm.make()?;
//!     let digest = tpm.hash(text)?;
//!     Ok(tpm.sign(&key, &digest)?.der())
//! }
//! ```

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod cbor;
pub mod ctap;
pub mod hid;
pub mod list;
pub mod page;
pub mod person;
pub mod service;
pub mod tpm;
pub mod watch;
