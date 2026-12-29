// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one decision about every answer of the TPM. It needs nothing else, so
//! that Anneal can read this file by itself.

/// Whether an answer may be read: `came` bytes arrived, the answer says that
/// it has `said` bytes, and its `code` is 0, which means yes.
pub(crate) const fn usable(said: u32, came: u32, code: u32) -> bool {
    (said == came) & (code == 0)
}
