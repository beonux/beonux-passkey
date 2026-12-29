// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The messages of `/dev/uhid`, through which Linux shows a program as a USB
//! device. They are written in `linux/uhid.h`.

use crate::hid::Packet;

/// The longest message.
pub const LONGEST: usize = 4 + 4376;

const DESTROY: u32 = 1;
const START: u32 = 2;
const CLOSE: u32 = 5;
const OUTPUT: u32 = 6;
const GET_REPORT: u32 = 9;
const GET_REPORT_REPLY: u32 = 10;
const CREATE: u32 = 11;
const INPUT: u32 = 12;
const SET_REPORT: u32 = 13;
const SET_REPORT_REPLY: u32 = 14;

const USB: u16 = 3;
const NAME: &str = "Beonux passkeys";

/// The error EIO: this device has no reports to ask for.
const NOTHING_TO_SAY: [u8; 2] = 5_u16.to_ne_bytes();

/// What makes this a security key: the page of FIDO, 64 bytes in, 64 out.
const DESCRIPTOR: [u8; 34] = [
    0x06, 0xD0, 0xF1, 0x09, 0x01, 0xA1, 0x01, 0x09, 0x20, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08,
    0x95, 0x40, 0x81, 0x02, 0x09, 0x21, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x40, 0x91,
    0x02, 0xC0,
];

/// What Linux says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A program sent this packet.
    Packet(Packet),
    /// Linux waits for this answer.
    Answer(Vec<u8>),
    /// The security key is there. What was sent to an earlier one came before.
    Started,
    /// No program has the security key open any more.
    Closed,
    /// Nothing that matters here.
    Other,
}

/// The message that makes the security key appear.
#[must_use]
pub fn create() -> Vec<u8> {
    let mut out = CREATE.to_ne_bytes().to_vec();
    out.extend(NAME.as_bytes());
    out.resize(4 + 128 + 64 + 64, 0);
    out.extend((DESCRIPTOR.len() as u16).to_ne_bytes());
    out.extend(USB.to_ne_bytes());
    // No maker, product, version or country: there is no such USB device.
    out.extend([0; 16]);
    out.extend(DESCRIPTOR);
    out
}

/// The message that takes the security key away, from every program that has
/// it open too.
#[must_use]
pub fn destroy() -> Vec<u8> {
    DESTROY.to_ne_bytes().to_vec()
}

/// The message that sends a packet to the programs.
#[must_use]
pub fn input(packet: &Packet) -> Vec<u8> {
    let size = (packet.len() as u16).to_ne_bytes();
    [&INPUT.to_ne_bytes()[..], &size, packet].concat()
}

/// Reads a message of Linux.
#[must_use]
pub fn event(message: &[u8]) -> Event {
    let Some((kind, rest)) = message.split_first_chunk() else {
        return Event::Other;
    };
    match u32::from_ne_bytes(*kind) {
        START => Event::Started,
        CLOSE => Event::Closed,
        OUTPUT => packet(rest).map_or(Event::Other, Event::Packet),
        // Both replies are longer in C; Linux takes the rest for zeros.
        GET_REPORT => refuse(GET_REPORT_REPLY, rest),
        SET_REPORT => refuse(SET_REPORT_REPLY, rest),
        _ => Event::Other,
    }
}

/// The 64 bytes after the number of the report, which is 0.
fn packet(rest: &[u8]) -> Option<Packet> {
    rest.get(1..65)?.try_into().ok()
}

fn refuse(reply: u32, rest: &[u8]) -> Event {
    let Some(id) = rest.get(..4) else {
        return Event::Other;
    };
    Event::Answer([&reply.to_ne_bytes()[..], id, &NOTHING_TO_SAY].concat())
}
