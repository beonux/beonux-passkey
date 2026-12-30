// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No answer of a TPM, right or wrong, makes the program stop.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

use beonux_passkey::tpm::{Key, Tpm};
use libfuzzer_sys::fuzz_target;
use std::io::{self, Read, Write};

/// Answers each command with the next piece, under a header that is right.
struct Fuzzed(std::vec::IntoIter<Vec<u8>>);

impl Write for Fuzzed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Fuzzed {
    fn read(&mut self, mut into: &mut [u8]) -> io::Result<usize> {
        let body = self.0.next().unwrap_or_default();
        let count = 10 + body.len();
        let long = u32::try_from(count).map_err(io::Error::other)?;
        into.write_all(&[&[0x80, 2][..], &long.to_be_bytes(), &[0; 4], &body].concat())?;
        Ok(count)
    }
}

fuzz_target!(|bytes: &[u8]| {
    let pieces = bytes.split(|byte| *byte == 0xFF).map(<[u8]>::to_vec);
    let pieces: Vec<_> = pieces.collect();
    let tpm = || Tpm::new(Fuzzed(pieces.clone().into_iter()));
    if let Ok(key) = tpm().make() {
        assert!(key.point().is_ok());
        let _ = tpm().sign(&key, &[1; 32]).map(|signature| signature.der());
    }
    let (private, public) = (vec![], bytes.to_vec());
    let _ = Key { private, public }.point();
    let _ = tpm().hash(b"text");
});
