// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How a TPM writes numbers and texts: the highest byte first, and the length
//! before each text.

use super::Error;

/// Reads an answer from its beginning to its end, and never past it.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    /// Begins at the first byte.
    #[must_use]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    /// The next `count` bytes.
    ///
    /// # Errors
    ///
    /// Fails when fewer are left, and then takes none.
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = self.rest.split_at_checked(count).ok_or(Error::Short)?;
        self.rest = rest;
        Ok(taken)
    }

    /// The next two bytes, as a number.
    ///
    /// # Errors
    ///
    /// Fails when fewer are left.
    pub fn short(&mut self) -> Result<u16, Error> {
        let bytes = self.take(2)?;
        Ok(u16::from(bytes[0]) << 8 | u16::from(bytes[1]))
    }

    /// The next four bytes, as a number.
    ///
    /// # Errors
    ///
    /// Fails when fewer are left.
    pub fn long(&mut self) -> Result<u32, Error> {
        let bytes = self.take(4)?;
        let number = bytes
            .iter()
            .fold(0, |sum, byte| sum << 8 | u32::from(*byte));
        Ok(number)
    }

    /// A text with its length before it.
    ///
    /// # Errors
    ///
    /// Fails when the length says more than is left.
    pub fn sized(&mut self) -> Result<&'a [u8], Error> {
        let count = self.short()?;
        self.take(usize::from(count))
    }

    /// Says that nothing more may follow.
    ///
    /// # Errors
    ///
    /// Fails when something does.
    pub fn end(&self) -> Result<(), Error> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(Error::Unexpected)
        }
    }
}

/// Writes `bytes` with their length before them.
///
/// # Errors
///
/// Fails when they are longer than two bytes can say.
pub fn sized(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let count = u16::try_from(bytes.len()).map_err(|_| Error::Long)?;
    Ok([&count.to_be_bytes(), bytes].concat())
}
