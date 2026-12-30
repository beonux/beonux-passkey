// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How long each step takes. The first four use `swtpm`, a TPM in software; a
//! real chip is much slower, and `make bench` shows what this program adds.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../tests/accounts/mod.rs"]
mod accounts;
#[path = "../tests/bus/mod.rs"]
mod bus;
#[path = "../tests/common/mod.rs"]
mod common;

use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::answer::{self, Account, NewKey, Person};
use beonux_passkey::ctap::Request;
use beonux_passkey::ctap::User;
use beonux_passkey::hid::{Link, Packet, Task};
use beonux_passkey::list::{Accounts, Kept, List, Passkey, Store, MOST};
use beonux_passkey::page::{words, Order};
use beonux_passkey::service::{uhid, Service};
use beonux_passkey::tpm::{Key, Tpm};
use common::Swtpm;
use std::hint::black_box;
use std::sync::mpsc::channel;
use std::sync::Arc;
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
    let mut tpm = Tpm::new(swtpm.socket());
    let key = tpm.make().expect("a key");
    let signature = tpm.sign(&key, &[1; 32]).expect("a signature");
    println!("the middle of 99 rounds");
    time("make a key", || tpm.make());
    time("sign", || tpm.sign(&key, &[1; 32]));
    time("hash 200 bytes", || tpm.hash(&[1; 200]));
    time("read the point of a key", || key.point());
    time("write a signature in DER", || signature.der());
    messages();
    lists();
    service(Tpm::new(swtpm.socket()));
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

/// The longest list that a person can have.
fn longest() -> List {
    let mut list = List::default();
    for number in 0..MOST {
        let mut id = [0; 32];
        id[..8].copy_from_slice(&number.to_be_bytes());
        let (name, display_name) = (Some("anna@example.org".to_owned()), None);
        let (private, public) = (vec![1; 126], vec![2; 86]);
        let new = Passkey {
            id,
            website: format!("{number}.example"),
            user: User {
                id: id.to_vec(),
                name,
                display_name,
            },
            key: Key { private, public },
            discoverable: true,
            made: 0,
        };
        list.add(new).expect("there is room");
    }
    list
}

fn lists() {
    let list = longest();
    let bytes = list.write();
    let folder = std::env::temp_dir().join(format!("beonux-passkey-bench-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let people = Accounts::at(accounts::accounts(&folder, &[7]));
    let store = Store::open(folder.clone(), people).expect("the folder is there");
    let kept = Kept::Own(list.clone());
    time("find a passkey among 1000", || {
        list.find("7.example", &[]).len()
    });
    time("read a list of 1000", || List::read(&bytes));
    time("write a list of 1000", || list.write());
    time("keep a list of 1000 on the disk", || store.write(7, &list));
    time("read a list of 1000 from the disk", || store.read(7));
    time("look for accounts that are gone", || store.tidy());
    time("read a request of the page", || {
        words::Request::read(b"erase earlier\n")
    });
    time("list 1000 passkeys for the page", || words::answer(&kept));
    let _ = std::fs::remove_dir_all(&folder);
}

/// The way through the service. The question to the person is left out: its
/// time is that of the person.
fn service(tpm: Tpm) {
    let fake = bus::Fake::new("bench");
    let people = Accounts::at(accounts::accounts(&fake.folder, &[]));
    let store = Store::open(fake.folder.clone(), people).expect("the folder is there");
    let mut service = Service::new(tpm, Arc::new(store), fake.bus.clone(), Instant::now());
    let mut hello = [0xFF; 64];
    hello[4..7].copy_from_slice(&[0x86, 0, 8]);
    service.packet(&hello, Instant::now());
    let mut about = [0; 64];
    about[..8].copy_from_slice(&[0, 0, 0, 1, 0x90, 0, 1, 4]);
    let output = [&[6, 0, 0, 0, 0][..], &about, &[0; 4035]].concat();
    time("show a security key", uhid::create);
    time("read a message of Linux", || uhid::event(&output));
    time("write a message to Linux", || uhid::input(&about));
    time("serve a request that asks nobody", || {
        service.packet(&about, Instant::now())
    });
    time("serve one step of waiting", || service.step(Instant::now()));
    time("refuse an order of the page", || {
        let ((answer, answers), left) = (channel(), Arc::default());
        let (owner, wanted) = (1001, words::Wanted::Erase);
        let order = Order {
            owner,
            wanted,
            answer,
            left,
        };
        service.order(order, Instant::now());
        answers.try_recv()
    });
}
