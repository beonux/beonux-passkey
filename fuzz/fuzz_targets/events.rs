// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No message of `/dev/uhid` makes the program stop, a packet is what came
//! after the number of the report, and an answer names what was asked.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

use beonux_passkey::service::uhid::{self, Event};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| match uhid::event(bytes) {
    Event::Packet(packet) => {
        assert_eq!(packet, bytes[5..69]);
        assert_eq!(uhid::input(&packet)[6..], packet);
    }
    Event::Answer(answer) => assert_eq!(answer[4..8], bytes[4..8]),
    Event::Started | Event::Closed | Event::Other => {}
});
