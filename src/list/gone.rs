// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one decision that erases a list. It needs nothing else, so that Anneal
//! can read this file by itself.

/// Whether the account of a list is gone. `complete`: the list of accounts
/// was read to its end and makes sense. `named`: the account is in it.
pub(crate) const fn gone(complete: bool, named: bool) -> bool {
    complete & !named
}
