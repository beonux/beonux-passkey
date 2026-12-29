// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Passkeys kept on the computer, in its security chip.
//!
//! This is the first step of `docs/DESIGN.md`: the language of the TPM.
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

pub mod tpm;
