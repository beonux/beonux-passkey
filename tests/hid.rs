// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Packets between programs and the security key.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_passkey::hid::{Link, Packet, Reply, Task, LONGEST};

const EVERYONE: u32 = 0xFFFF_FFFF;

fn packet(channel: u32, rest: &[u8]) -> Packet {
    let mut out = [0; 64];
    out[..4].copy_from_slice(&channel.to_be_bytes());
    out[4..4 + rest.len()].copy_from_slice(rest);
    out
}

/// A message as a program sends it.
fn message(channel: u32, command: u8, data: &[u8]) -> Vec<Packet> {
    let count = u16::try_from(data.len()).expect("a short message");
    let (first, rest) = data.split_at(data.len().min(57));
    let head = [&[command | 0x80][..], &count.to_be_bytes(), first].concat();
    let mut out = vec![packet(channel, &head)];
    for (sequence, part) in (0..).zip(rest.chunks(59)) {
        out.push(packet(channel, &[&[sequence], part].concat()));
    }
    out
}

/// Sends all packets and gives the last reply; the others must be empty.
fn send(link: &mut Link, packets: &[Packet]) -> Reply {
    let (last, before) = packets.split_last().expect("a packet");
    for packet in before {
        assert_eq!(link.receive(packet), Reply::default());
    }
    link.receive(last)
}

/// Puts an answer together again: channel, command and data.
fn joined(packets: &[Packet]) -> (u32, u8, Vec<u8>) {
    let first = packets.first().expect("a packet");
    let channel = u32::from_be_bytes([first[0], first[1], first[2], first[3]]);
    let count = usize::from(first[5]) * 256 + usize::from(first[6]);
    let mut data = first[7..].to_vec();
    for (sequence, packet) in (0..).zip(&packets[1..]) {
        assert_eq!((&packet[..4], packet[4]), (&first[..4], sequence));
        data.extend(&packet[5..]);
    }
    assert!(data.len() < count + 59 || packets.len() == 1);
    assert!(data[count..].iter().all(|byte| *byte == 0));
    data.truncate(count);
    (channel, first[4] & 0x7F, data)
}

fn open(link: &mut Link) -> u32 {
    let reply = send(link, &message(EVERYONE, 0x06, &[9; 8]));
    let (channel, command, data) = joined(&reply.packets);
    assert_eq!(
        (channel, command, &data[..8]),
        (EVERYONE, 0x06, &[9; 8][..])
    );
    assert_eq!(data[12..], [2, 0, 0, 1, 0x0C]);
    assert_eq!(reply.task, None);
    u32::from_be_bytes([data[8], data[9], data[10], data[11]])
}

fn begin(link: &mut Link, channel: u32, data: &[u8]) -> u64 {
    let reply = send(link, &message(channel, 0x10, data));
    let Some(Task::Begin {
        number,
        channel: from,
        message,
    }) = reply.task
    else {
        panic!("no request: {reply:?}");
    };
    assert_eq!(from, channel);
    assert_eq!((message.as_slice(), reply.packets.len()), (data, 0));
    number
}

/// The error in a reply, which holds nothing else.
fn error(reply: &Reply) -> (u32, u8) {
    let (channel, command, data) = joined(&reply.packets);
    assert_eq!((command, data.len(), &reply.task), (0x3F, 1, &None));
    (channel, data[0])
}

#[test]
fn each_program_gets_a_channel_of_its_own() {
    let mut link = Link::default();
    let (first, second) = (open(&mut link), open(&mut link));
    assert_ne!(first, second);
    assert!(first != 0 && second != EVERYONE);
}

#[test]
fn messages_of_every_length_arrive_and_leave() {
    let mut link = Link::default();
    let channel = open(&mut link);
    for length in [0, 1, 56, 57, 58, 116, 117, 1000, LONGEST] {
        let data: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
        let echo = send(&mut link, &message(channel, 0x01, &data));
        assert_eq!(joined(&echo.packets), (channel, 0x01, data.clone()));
        if length > 0 {
            let number = begin(&mut link, channel, &data);
            let answer = link.answer(number, &data);
            assert_eq!(joined(&answer), (channel, 0x10, data));
        }
    }
    let number = begin(&mut link, channel, &[4]);
    let long = link.answer(number, &vec![0; LONGEST + 1]);
    assert_eq!(joined(&long), (channel, 0x3F, vec![0x7F]));
}

#[test]
fn an_unknown_channel_gets_an_error_and_no_request() {
    let mut link = Link::default();
    let channel = open(&mut link);
    for unknown in [0, channel + 1, EVERYONE] {
        let reply = send(&mut link, &message(unknown, 0x10, &[4]));
        assert_eq!(error(&reply), (unknown, 0x0B));
        assert_eq!(link.receive(&packet(unknown, &[0])), Reply::default());
    }
    let reply = send(&mut link, &message(channel + 1, 0x06, &[1; 8]));
    assert_eq!(error(&reply), (channel + 1, 0x0B));
}

#[test]
fn unknown_commands_and_wrong_lengths_are_refused() {
    let mut link = Link::default();
    let channel = open(&mut link);
    for command in [0x03, 0x08, 0x04, 0x3B, 0x3F, 0x40] {
        let reply = send(&mut link, &message(channel, command, &[1]));
        assert_eq!(error(&reply), (channel, 0x01));
    }
    let empty = send(&mut link, &message(channel, 0x10, &[]));
    assert_eq!(error(&empty), (channel, 0x03));
    let long = link.receive(&packet(channel, &[0x90, 0xFF, 0xFF]));
    assert_eq!(error(&long), (channel, 0x03));
    let init = send(&mut link, &message(EVERYONE, 0x06, &[1; 7]));
    assert_eq!(error(&init), (EVERYONE, 0x03));
}

#[test]
fn a_packet_out_of_order_ends_the_message() {
    let mut link = Link::default();
    let channel = open(&mut link);
    let packets = message(channel, 0x10, &[7; 300]);
    link.receive(&packets[0]);
    assert_eq!(error(&link.receive(&packets[2])), (channel, 0x04));
    // The rest belongs to nothing now.
    assert_eq!(link.receive(&packets[1]), Reply::default());
    link.receive(&packets[0]);
    assert_eq!(error(&link.receive(&packets[0])), (channel, 0x04));
    begin(&mut link, channel, &[7; 300]);
}

#[test]
fn others_wait_while_one_is_busy() {
    let mut link = Link::default();
    let (one, other) = (open(&mut link), open(&mut link));
    let packets = message(one, 0x10, &[7; 100]);
    link.receive(&packets[0]);
    let reply = send(&mut link, &message(other, 0x01, &[1]));
    assert_eq!(error(&reply), (other, 0x06));
    assert_eq!(link.receive(&packet(other, &[0])), Reply::default());
    assert!(link.receive(&packets[1]).task.is_some());
    for channel in [one, other] {
        let reply = send(&mut link, &message(channel, 0x10, &[1]));
        assert_eq!(error(&reply), (channel, 0x06));
    }
    // A new program may still introduce itself.
    open(&mut link);
}

#[test]
fn only_the_program_that_asked_can_cancel() {
    let mut link = Link::default();
    let (one, other) = (open(&mut link), open(&mut link));
    let cancel = |link: &mut Link, channel| send(link, &message(channel, 0x11, &[]));
    assert_eq!(cancel(&mut link, one), Reply::default());
    let number = begin(&mut link, one, &[1]);
    assert_eq!(cancel(&mut link, other), Reply::default());
    let reply = cancel(&mut link, one);
    assert_eq!(
        (reply.packets.len(), reply.task),
        (0, Some(Task::Cancel { number }))
    );
    assert_eq!(
        joined(&link.answer(number, &[0x2D])),
        (one, 0x10, vec![0x2D])
    );
}

#[test]
fn a_program_that_begins_again_gets_no_old_answer() {
    let mut link = Link::default();
    let (one, other) = (open(&mut link), open(&mut link));
    let old = begin(&mut link, one, &[1]);
    let init = send(&mut link, &message(other, 0x06, &[3; 8]));
    assert_eq!(init.task, None);
    let init = send(&mut link, &message(one, 0x06, &[3; 8]));
    assert_eq!(init.task, Some(Task::Forget { number: old }));
    let (channel, _, data) = joined(&init.packets);
    assert_eq!((channel, &data[8..12]), (one, &one.to_be_bytes()[..]));
    let new = begin(&mut link, one, &[2]);
    assert!(link.answer(old, &[0]).is_empty());
    assert_eq!(joined(&link.answer(new, &[0])).2, [0]);
    assert!(link.answer(new, &[0]).is_empty());
    // It also drops a message that was not whole yet.
    link.receive(&message(one, 0x10, &[7; 100])[0]);
    send(&mut link, &message(one, 0x06, &[3; 8]));
    begin(&mut link, one, &[1]);
}

#[test]
fn a_busy_link_says_so_and_gives_up_half_a_message() {
    let mut link = Link::default();
    let channel = open(&mut link);
    assert!(link.waiting().is_empty() && link.expire().is_empty());
    link.receive(&message(channel, 0x10, &[7; 100])[0]);
    assert!(link.waiting().is_empty());
    assert_eq!(joined(&link.expire()), (channel, 0x3F, vec![0x05]));
    begin(&mut link, channel, &[1]);
    assert_eq!(joined(&link.waiting()), (channel, 0x3B, vec![2]));
    assert!(link.expire().is_empty());
}
