// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No message of a browser makes the program stop, and what is accepted is
//! written back byte for byte the same.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::Request;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(value) = Value::read(bytes) {
        assert_eq!(value.write(), bytes);
    }
    if let Ok(Request::SignIn(asked)) = Request::read(bytes) {
        assert!(!asked.website.is_empty() && asked.website.is_ascii());
    }
});
