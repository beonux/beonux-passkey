// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No damaged file makes the program stop, and a list that is accepted is
//! written back byte for byte the same.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

use beonux_passkey::list::List;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let Some(list) = List::read(bytes) else {
        return;
    };
    assert_eq!(list.write(), bytes);
    for passkey in list.all() {
        assert!(list.knows(&passkey.website, &[passkey.id.to_vec()]));
        let other = format!("{}.", passkey.website);
        assert!(!list.find(&other, &[]).contains(&passkey));
    }
});
