// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one decision about which passkeys a website may use. It needs nothing
//! else, so that Anneal can read this file by itself.

/// Whether a passkey is offered. `same_website`: it was made for the website
/// that asks. `named`: the website named it. `any`: the website named none
/// and takes any. `discoverable`: it was made to be found without its number.
pub(crate) const fn offered(
    same_website: bool,
    named: bool,
    any: bool,
    discoverable: bool,
) -> bool {
    same_website & (named | (any & discoverable))
}
