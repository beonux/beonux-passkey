// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How long each step takes. The first four use `swtpm`, a TPM in software; a
//! real chip is much slower, and `make bench` shows what this program adds.

#[path = "../tests/common/mod.rs"]
mod common;

use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::answer::{self, Account, NewKey, Person};
use beonux_passkey::ctap::Request;
use beonux_passkey::hid::{Link, Packet, Task};
use common::Swtpm;
use std::hint::black_box;
use std::time::Instant;

fn time<T>(name: &str, mut step: impl FnMut() -> T) {
    let mut rounds: Vec<_> = (0..99)
        .map(|_| {
            let start = Instant::now();
            black_box(step());
            start.elapsed()
        })
        .collect();
    rounds.sort_unstable();
    println!("{name:<34} {:>10.1} µs", rounds[49].as_secs_f64() * 1e6);
}

fn main() {
    let swtpm = Swtpm::start("bench");
    let mut tpm = swtpm.connect();
    let key = tpm.make().expect("a key");
    let signature = tpm.sign(&key, &[1; 32]).expect("a signature");
    println!("the middle of 99 rounds");
    time("make a key", || tpm.make());
    time("sign", || tpm.sign(&key, &[1; 32]));
    time("hash 200 bytes", || tpm.hash(&[1; 200]));
    time("read the point of a key", || key.point());
    time("write a signature in DER", || signature.der());
    messages();
}

/// A request to sign in that names twenty passkeys, about as long as they get.
fn request() -> Vec<u8> {
    let id = [7; 32];
    let passkey = Value::map(vec![
        (Value::Text("id"), Value::Bytes(&id)),
        (Value::Text("type"), Value::Text("public-key")),
    ]);
    let map = Value::map(vec![
        (Value::Number(1), Value::Text("example.org")),
        (Value::Number(2), Value::Bytes(&id)),
        (Value::Number(3), Value::List(vec![passkey; 20])),
    ]);
    [&[2][..], &map.write()].concat()
}

/// The packets of `message` on channel 1.
fn packets(message: &[u8]) -> Vec<Packet> {
    let mut link = Link::default();
    let mut hello = [0xFF; 64];
    hello[4..7].copy_from_slice(&[0x86, 0, 8]);
    link.receive(&hello);
    let mut ask = [0; 64];
    ask[..8].copy_from_slice(&[0, 0, 0, 1, 0x90, 0, 1, 4]);
    link.receive(&ask);
    link.answer(1, message)
}

fn messages() {
    let message = request();
    let sent = packets(&message);
    let map = Value::read(&message[1..]).expect("a right message");
    let data = answer::signed_in(&[1; 32], Person::Verified);
    let point = ([1; 32], [2; 32]);
    let (id, point) = (&[3; 32], &point);
    let (user, count) = (None, None);
    let account = Account { id, user, count };
    time("read CBOR, 20 passkeys", || Value::read(&message[1..]));
    time("write CBOR, 20 passkeys", || map.write());
    time("read a request to sign in", || Request::read(&message));
    time("split an answer into packets", || packets(&message));
    time("join a request from packets", || {
        let mut link = Link::default();
        link.receive(&packets(&[])[0]);
        let replies = sent.iter().map(|packet| link.receive(packet));
        replies
            .filter_map(|reply| reply.task)
            .collect::<Vec<Task>>()
    });
    time("answer a sign-in", || {
        answer::sign_in(account, Person::Verified, &data, &[9; 70])
    });
    time("answer with a new passkey", || {
        answer::make(&answer::made(&[1; 32], NewKey { id, point }), &[9; 70])
    });
    time("say what it can do", answer::about);
}
