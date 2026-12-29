// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A signature, in the form that websites expect.

/// The two numbers of an ECDSA signature on P-256, the highest byte first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signature {
    /// The first number.
    pub r: [u8; 32],
    /// The second number.
    pub s: [u8; 32],
}

impl Signature {
    /// Writes both numbers in DER, as WebAuthn asks for it.
    #[must_use]
    pub fn der(&self) -> Vec<u8> {
        let numbers = [number(&self.r), number(&self.s)].concat();
        tagged(0x30, &numbers)
    }
}

/// A number above zero in DER: no zeros in front, except one when the first
/// bit would otherwise mean "below zero".
fn number(bytes: &[u8; 32]) -> Vec<u8> {
    let zeros = bytes.iter().take(31).take_while(|byte| **byte == 0).count();
    let digits = &bytes[zeros..];
    if digits[0] < 0x80 {
        tagged(0x02, digits)
    } else {
        tagged(0x02, &[&[0], digits].concat())
    }
}

/// `content` holds 70 bytes at most, so its length fits in one byte.
fn tagged(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag, content.len().to_le_bytes()[0]];
    out.extend(content);
    out
}
