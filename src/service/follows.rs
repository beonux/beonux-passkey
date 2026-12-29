// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one decision about a further account. It needs nothing else, so that
//! Anneal can read this file by itself.

/// Whether the next account of a sign-in may be signed without a new
/// question: the same program wants it, the same person is in front of the
/// screen, and the last answer is not long ago.
pub(crate) const fn follows(program: bool, person: bool, soon: bool) -> bool {
    program & person & soon
}
