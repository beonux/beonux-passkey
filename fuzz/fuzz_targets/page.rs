// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Lines of a page, and lists shown to it: whatever a website chose as a
//! name, each passkey stays one line with five parts.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

use beonux_passkey::list::{Kept, List};
use beonux_passkey::page::words::{answer, Request};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if Request::read(data).is_some() {
        assert_eq!(data.iter().filter(|byte| **byte == b'\n').count(), 1);
    }
    let Some(list) = List::read(data) else {
        return;
    };
    let count = list.all().len();
    let said = answer(&Kept::Own(list));
    let mut lines = said.split_terminator('\n');
    assert_eq!(lines.next(), Some(&*format!("passkeys {count}")));
    let whole = lines.filter(|line| line.split('\t').count() == 5);
    assert_eq!(whole.count(), count);
});
