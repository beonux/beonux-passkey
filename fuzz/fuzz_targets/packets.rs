// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! No packets make the program stop, and each packet that is sent carries the
//! channel of a program.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![no_main]

use beonux_passkey::hid::{Link, Task};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let mut link = Link::default();
    for part in bytes.chunks(12) {
        let mut packet = [0; 64];
        packet[..part.len()].copy_from_slice(part);
        let reply = link.receive(&packet);
        assert!(reply.packets.iter().all(|sent| sent[..4] == packet[..4]));
        match reply.task {
            Some(Task::Begin {
                number,
                channel,
                message,
            }) if part.len() % 2 == 0 => {
                assert_eq!(channel.to_be_bytes(), packet[..4]);
                assert!(!message.is_empty());
                assert!(!link.waiting().is_empty());
                assert!(!link.answer(number, &message).is_empty());
            }
            Some(Task::Forget { number }) => assert!(link.answer(number, &[0]).is_empty()),
            _ => {}
        }
    }
    link.expire();
});
