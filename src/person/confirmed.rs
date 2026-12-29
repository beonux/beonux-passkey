// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one decision about a yes. It needs nothing else, so that Anneal can
//! read this file by itself.

/// Whether a person said yes. `allowed` and `open` are the answer of polkit:
/// it allows the action, or it would need to ask first. `present`: the person
/// who was asked is still in front of the screen.
pub(crate) const fn confirmed(allowed: bool, open: bool, present: bool) -> bool {
    allowed & !open & present
}
