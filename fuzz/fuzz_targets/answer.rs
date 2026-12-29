// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No answer of a TPM, right or wrong, makes the program stop.
#![no_main]

use beonux_passkey::tpm::{Key, Tpm};
use libfuzzer_sys::fuzz_target;
use std::io::{self, Read, Write};

/// Answers each command with the next piece, under a header that is right.
struct Fuzzed<'a>(std::slice::Split<'a, u8, fn(&u8) -> bool>);

impl Write for Fuzzed<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Fuzzed<'_> {
    fn read(&mut self, mut into: &mut [u8]) -> io::Result<usize> {
        let body = self.0.next().unwrap_or_default();
        let count = 10 + body.len();
        let long = u32::try_from(count).map_err(io::Error::other)?;
        into.write_all(&[&[0x80, 2][..], &long.to_be_bytes(), &[0; 4], body].concat())?;
        Ok(count)
    }
}

fuzz_target!(|bytes: &[u8]| {
    let tpm = || Tpm::new(Fuzzed(bytes.split(|byte| *byte == 0xFF)));
    if let Ok(key) = tpm().make() {
        assert!(key.point().is_ok());
        let _ = tpm().sign(&key, &[1; 32]).map(|signature| signature.der());
    }
    let (private, public) = (vec![], bytes.to_vec());
    let _ = Key { private, public }.point();
    let _ = tpm().hash(b"text");
});
