// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one decision about leaving the person out. It needs nothing else, so
//! that Anneal can read this file by itself.

/// Whether a request to sign in is only a look whether a passkey is there.
/// `present`: the browser wants the person to be there. `verified`: it wants
/// to know who it is. Every other request asks for the password or the
/// fingerprint.
pub(crate) const fn silent(present: bool, verified: bool) -> bool {
    !(present | verified)
}
