// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The whole way of a request: packets of a browser, the question, a TPM in
//! software, and the answer.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../accounts/mod.rs"]
mod accounts;
#[path = "../bus/mod.rs"]
mod bus;
#[path = "../common/mod.rs"]
mod common;
mod desk;
#[path = "../openssl/mod.rs"]
mod openssl;
mod page;
mod run;
mod socket;

use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::{answer::about, User};
use beonux_passkey::list::{List, Passkey, MOST};
use beonux_passkey::service::{REST, STEP, TO_ANSWER};
use beonux_passkey::tpm::Key;
use bus::YES;
use desk::{joined, waits, Desk, ALWAYS, NO};
use openssl::{accepted, openssl};
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::{fs, thread};
use Value::{Bool, Bytes, List as Values, Number, Text};

/// Long enough for the same message to be a new wish.
const LATER: Duration = Duration::from_secs(3);

fn named<'a>(entries: &[(&'a str, Value<'a>)]) -> Value<'a> {
    let entry = |(name, value): &(&'a str, Value<'a>)| (Text(name), value.clone());
    Value::map(entries.iter().map(entry).collect())
}

fn passkeys<'a>(ids: &'a [Vec<u8>]) -> Value<'a> {
    let one = |id: &'a Vec<u8>| named(&[("id", Bytes(id)), ("type", Text("public-key"))]);
    Values(ids.iter().map(one).collect())
}

fn message(command: u8, entries: Vec<(i64, Value<'_>)>) -> Vec<u8> {
    let entry = |(number, value)| (Number(number), value);
    let map = Value::map(entries.into_iter().map(entry).collect());
    [&[command][..], &map.write()].concat()
}

/// "Make a passkey for `account` at `website`."
fn make(website: &str, account: &[u8], exclude: &[Vec<u8>]) -> Vec<u8> {
    let kind = named(&[("alg", Number(-7)), ("type", Text("public-key"))]);
    let entries = vec![
        (1, Bytes(&[7; 32])),
        (2, named(&[("id", Text(website))])),
        (3, named(&[("id", Bytes(account)), ("name", Text("anna"))])),
        (4, Values(vec![kind])),
        (5, passkeys(exclude)),
        (7, named(&[("rk", Bool(true))])),
    ];
    message(1, entries)
}

/// "Sign in to `website`", with one of `allow` when there are any.
fn sign_in(website: &str, allow: &[Vec<u8>], silent: bool) -> Vec<u8> {
    let mut entries = vec![(1, Text(website)), (2, Bytes(&[8; 32]))];
    if !allow.is_empty() {
        entries.push((3, passkeys(allow)));
    }
    if silent {
        entries.push((5, named(&[("up", Bool(false))])));
    }
    message(2, entries)
}

/// The values of an answer that says "fine".
fn fine(message: &[u8]) -> Value<'_> {
    assert_eq!(message[0], 0, "{message:x?}");
    Value::read(&message[1..]).expect("the form of CTAP")
}

fn bytes<'a>(map: &Value<'a>, number: i64) -> &'a [u8] {
    let Some(Bytes(bytes)) = map.get(&Number(number)) else {
        panic!("no bytes at {number}");
    };
    bytes
}

/// The account in the answer to a sign-in.
fn account(message: &[u8]) -> Option<Vec<u8>> {
    let map = fine(message);
    let Some(Bytes(id)) = map.get(&Number(4))?.get(&Text("id")) else {
        panic!("an account without its number");
    };
    Some(id.to_vec())
}

#[test]
fn a_passkey_is_made_and_signs_in() {
    let mut desk = Desk::new("whole");
    assert_eq!(desk.ask(1, &[4]), about());
    let made = desk.ask(1, &make("example.org", &[1], &[]));
    let data = bytes(&fine(&made), 2);
    let site = openssl(&["dgst", "-sha256", "-binary"], b"example.org");
    assert_eq!((&data[..32], data[32]), (&site[..], 0x45));
    let part = |from: usize| -> [u8; 32] { data[from..from + 32].try_into().expect("32") };
    let (id, point) = (part(55), (part(97), part(132)));
    let whole = openssl(
        &["dgst", "-sha256", "-binary"],
        &[point.0, point.1].concat(),
    );
    assert_eq!(id.to_vec(), whole);
    let proof = fine(&made).get(&Number(3)).cloned().expect("a proof");
    let Some(Bytes(signature)) = proof.get(&Text("sig")) else {
        panic!("no signature");
    };
    assert!(accepted(
        "made",
        &point,
        signature,
        &[data, &[7; 32]].concat()
    ));

    let signed = desk.ask(2, &sign_in("example.org", &[], false));
    let map = fine(&signed);
    let (data, signature) = (bytes(&map, 2), bytes(&map, 3));
    assert_eq!((&data[..32], data[32]), (&site[..], 0x05));
    assert!(accepted(
        "signed",
        &point,
        signature,
        &[data, &[8; 32]].concat()
    ));
    assert_eq!(account(&signed), Some(vec![1]));
    assert_eq!(map.get(&Number(5)), None);
    let kept = desk.list();
    assert_eq!((kept.all().len(), kept.all()[0].id), (1, id));
    assert!(kept.all()[0].made > 1_798_000_000);
}

#[test]
fn the_browser_hears_that_the_person_is_asked() {
    let mut desk = Desk::new("waits");
    desk.fake.set("wait", "");
    let first = desk.begin(1, &make("example.org", &[1], &[]));
    assert!(waits(&first));
    assert_eq!(desk.service.rest(), STEP);
    for _ in 0..25 {
        let packets = desk.step(STEP);
        assert!(waits(&packets));
    }
    assert!(desk.list().all().is_empty());
    fs::remove_file(desk.fake.folder.join("wait")).expect("the person answers");
    let made = desk.finish(first);
    assert_eq!(made[0], 0);
    assert_eq!(desk.service.rest(), REST);
    assert!(desk.step(STEP).is_empty());
}

#[test]
fn without_a_yes_nothing_is_made() {
    let mut desk = Desk::new("no");
    let wish = make("example.org", &[1], &[]);
    desk.fake.set("answer", NO);
    assert_eq!(desk.ask(1, &wish), [0x27]);
    desk.step(LATER);
    desk.fake.set("answer", "strange");
    assert_eq!(desk.ask(1, &wish), [0x7F]);
    desk.fake.set("wait", "");
    // Nobody answers.
    assert!(waits(&desk.begin(1, &wish)));
    assert!(waits(&desk.step(TO_ANSWER)));
    assert_eq!(joined(&desk.step(STEP)), [0x2F]);
    // The browser does not want it any more.
    assert!(waits(&desk.begin(1, &wish)));
    assert_eq!(joined(&desk.send(1, 0x91, &[])), [0x2D]);
    // The program begins again, and hears nothing about the old request.
    assert!(waits(&desk.begin(1, &wish)));
    assert_eq!(desk.send(1, 0x86, &[0; 8])[0][4], 0x86);
    assert!(desk.step(STEP).is_empty());
    assert!(desk.list().all().is_empty());
}

#[test]
fn a_no_is_not_asked_again() {
    let mut desk = Desk::new("again");
    let wish = make("example.org", &[1], &[]);
    desk.fake.set("answer", NO);
    assert_eq!(desk.ask(1, &wish), [0x27]);
    // Firefox sends the same message at once. Now the person would say yes.
    desk.fake.set("answer", YES);
    assert_eq!(joined(&desk.begin(1, &wish)), [0x30]);
    assert_eq!(joined(&desk.begin(1, &wish)), [0x30]);
    // Another message, another program, or later: a new question.
    assert_eq!(desk.ask(1, &make("example.org", &[2], &[]))[0], 0);
    assert_eq!(desk.ask(2, &wish)[0], 0);
    desk.step(LATER);
    assert_eq!(desk.ask(1, &wish)[0], 0);
}

#[test]
fn a_browser_that_closes_takes_its_question_along() {
    let mut desk = Desk::new("closed");
    let wish = make("example.org", &[1], &[]);
    for person in 1..=2 {
        desk.ask(1, &make("two.example", &[person], &[]));
    }
    desk.ask(1, &sign_in("two.example", &[], false));
    desk.service.closed();
    // The channels are gone, and with them the next account.
    assert_eq!(desk.send(u32::MAX, 0x86, &[0; 8])[0][18], 1);
    assert_eq!(desk.ask(1, &[8]), [0x30]);
    desk.fake.set("wait", "");
    assert!(waits(&desk.begin(1, &wish)));
    desk.service.closed();
    fs::remove_file(desk.fake.folder.join("wait")).expect("a late answer");
    for _ in 0..5 {
        thread::sleep(Duration::from_millis(20));
        assert!(desk.step(STEP).is_empty());
    }
    assert_eq!(desk.list().all().len(), 2);
}

#[test]
fn a_person_who_leaves_ends_the_question() {
    let mut desk = Desk::new("leaves");
    let (wish, seat) = (make("example.org", &[1], &[]), bus::SEAT);
    desk.fake.set("wait", "");
    assert!(waits(&desk.begin(1, &wish)));
    desk.fake.set("seat", "(so) \"\" \"/\"");
    assert!(waits(&desk.step(STEP)));
    assert_eq!(joined(&desk.step(Duration::from_secs(1))), [0x27]);
    desk.step(LATER);
    // Now nobody is there to ask.
    assert_eq!(desk.ask(1, &wish), [0x30]);
    desk.fake.set("seat", "strange");
    assert_eq!(desk.ask(1, &wish), [0x7F]);
    desk.fake.set("seat", seat);
    assert!(waits(&desk.begin(1, &wish)));
    desk.fake.set("seat", "strange");
    assert_eq!(joined(&desk.step(Duration::from_secs(2))), [0x7F]);
    desk.fake.set("seat", seat);
    desk.fake.set("manager", "u 0");
    assert_eq!(desk.ask(1, &wish), [0x7F]);
}

#[test]
fn a_website_without_a_passkey_asks_nobody() {
    let mut desk = Desk::new("none");
    desk.ask(1, &make("one.example", &[1], &[]));
    desk.fake.set("wait", "");
    let none = [("two.example", vec![]), ("one.example", vec![vec![9; 32]])];
    for (website, allow) in none {
        let look = sign_in(website, &allow, true);
        assert_eq!(joined(&desk.begin(1, &look)), [0x2E]);
        // Another key may have it, and the first answer counts as the person's choice: so there is none for long.
        assert!(waits(&desk.begin(1, &sign_in(website, &allow, false))));
        assert_eq!(desk.service.rest(), STEP);
        assert!(waits(&desk.step(TO_ANSWER)));
        assert_eq!(joined(&desk.step(STEP)), [0x2E]);
        assert!(desk.step(STEP).is_empty());
    }
    // A silent look is answered at once, and says that nobody was asked.
    let looked = joined(&desk.begin(1, &sign_in("one.example", &[], true)));
    let map = fine(&looked);
    assert_eq!((bytes(&map, 2)[32], map.get(&Number(4))), (0, None));
    assert_eq!(joined(&desk.begin(1, &[7])), [0x30]);
}

#[test]
fn a_browser_ends_the_wait_for_another_key() {
    let mut desk = Desk::new("elsewhere");
    let wish = sign_in("example.org", &[], false);
    assert!(waits(&desk.begin(1, &wish)));
    // The person touched the other key: the browser cancels here.
    assert_eq!(joined(&desk.send(1, 0x91, &[])), [0x2D]);
    assert!(desk.step(STEP).is_empty());
    // It begins again on its channel, or goes away.
    assert!(waits(&desk.begin(1, &wish)));
    desk.send(1, 0x86, &[0; 8]);
    assert!(desk.step(STEP).is_empty());
    assert!(waits(&desk.begin(1, &wish)));
    desk.service.closed();
    assert!(desk.step(STEP).is_empty());
    assert_eq!(desk.service.rest(), REST);
}

#[test]
fn a_passkey_that_is_removed_during_the_question_does_not_sign() {
    let mut desk = Desk::new("removed");
    desk.ask(1, &make("example.org", &[1], &[]));
    desk.fake.set("wait", "");
    let first = desk.begin(1, &sign_in("example.org", &[], false));
    assert!(waits(&first));
    desk.service
        .store()
        .write(1000, &List::default())
        .expect("a list");
    fs::remove_file(desk.fake.folder.join("wait")).expect("the person answers");
    assert_eq!(desk.finish(first), [0x2E]);
}

#[test]
fn an_account_gets_no_second_passkey_when_the_website_says_so() {
    let mut desk = Desk::new("exclude");
    desk.ask(1, &make("example.org", &[1], &[]));
    let id = desk.list().all()[0].id.to_vec();
    let wish = make("example.org", &[1], &[vec![9; 32], id.clone()]);
    assert_eq!(desk.ask(1, &wish), [0x19]);
    // It is asked for before the browser hears that there is one.
    desk.fake.set("answer", NO);
    assert_eq!(desk.ask(1, &wish), [0x27]);
    desk.fake.set("answer", YES);
    assert_eq!(desk.ask(1, &make("other.example", &[1], &[id]))[0], 0);
}

#[test]
fn several_accounts_come_one_after_the_other() {
    let mut desk = Desk::new("several");
    for person in 1..=3 {
        desk.ask(1, &make("example.org", &[person], &[]));
    }
    let wish = sign_in("example.org", &[], false);
    let first = desk.ask(1, &wish);
    assert_eq!(fine(&first).get(&Number(5)), Some(&Number(3)));
    assert_eq!(account(&first), Some(vec![3]));
    for person in [2, 1] {
        let next = desk.ask(1, &[8]);
        assert_eq!(
            (account(&next), fine(&next).get(&Number(5))),
            (Some(vec![person]), None)
        );
    }
    assert_eq!(desk.ask(1, &[8]), [0x30]);
    // Named by the website, one is enough, and its account is not told.
    let ids: Vec<_> = desk
        .list()
        .all()
        .iter()
        .map(|one| one.id.to_vec())
        .collect();
    let named = desk.ask(1, &sign_in("example.org", &ids, false));
    assert_eq!(
        (account(&named), fine(&named).get(&Number(5))),
        (None, None)
    );
    assert_eq!(desk.ask(1, &[8]), [0x30]);
}

#[test]
fn the_next_account_is_for_the_same_program_and_person_and_soon() {
    let mut desk = Desk::new("next");
    for person in 1..=2 {
        desk.ask(1, &make("example.org", &[person], &[]));
    }
    let (wish, seat) = (sign_in("example.org", &[], false), bus::SEAT);
    desk.ask(1, &wish);
    assert_eq!(desk.ask(2, &[8]), [0x30]);
    // The try of another program ended it.
    assert_eq!(desk.ask(1, &[8]), [0x30]);
    desk.ask(1, &wish);
    desk.step(Duration::from_secs(31));
    assert_eq!(desk.ask(1, &[8]), [0x30]);
    for (other, refusal) in [("(so) \"\" \"/\"", 0x30), ("strange", 0x7F)] {
        desk.ask(1, &wish);
        desk.fake.set("seat", other);
        assert_eq!(desk.ask(1, &[8]), [refusal]);
        desk.fake.set("seat", seat);
    }
}

#[test]
fn a_message_that_stops_halfway_is_given_up() {
    let mut desk = Desk::new("halfway");
    let packets = Desk::packets(1, 0x90, &make("example.org", &[1], &[]));
    assert!(desk.service.packet(&packets[0], desk.now).is_empty());
    assert_eq!(desk.service.rest(), STEP);
    assert!(desk.step(Duration::from_millis(400)).is_empty());
    // Another program that talks does not keep it alive.
    assert_eq!(desk.send(2, 0x81, &[1])[0][4..8], [0xBF, 0, 1, 6]);
    assert!(desk.step(Duration::from_millis(100)).is_empty());
    assert_eq!(desk.step(STEP)[0][4..8], [0xBF, 0, 1, 5]);
    assert!(desk.step(STEP).is_empty());
    assert_eq!(desk.ask(2, &[4]), about());
}

#[test]
fn a_full_or_damaged_list_takes_nothing() {
    let mut desk = Desk::new("full");
    let mut full = List::default();
    for number in 0..MOST {
        let mut id = [0; 32];
        id[..8].copy_from_slice(&number.to_be_bytes());
        let (name, display_name) = (None, None);
        let (private, public) = (vec![], vec![]);
        let one = Passkey {
            id,
            website: "old.example".to_owned(),
            user: User {
                id: id.to_vec(),
                name,
                display_name,
            },
            key: Key { private, public },
            discoverable: true,
            made: 0,
        };
        full.add(one).expect("there is room");
    }
    desk.service.store().write(1000, &full).expect("a list");
    let wish = make("example.org", &[1], &[]);
    assert_eq!(desk.ask(1, &wish), [0x28]);
    assert_eq!(desk.list(), full);
    fs::write(desk.fake.folder.join("lists/1000.list"), "damaged").expect("a file");
    assert_eq!(desk.ask(1, &wish), [0x7F]);
    assert_eq!(desk.ask(1, &sign_in("old.example", &[], false)), [0x7F]);
    fs::remove_file(desk.fake.folder.join("lists/1000.list")).expect("the file");
    // The disk takes nothing: no passkey is promised to the website.
    fs::create_dir(desk.fake.folder.join("lists/1000.new")).expect("in the way");
    assert_eq!(desk.ask(1, &wish), [0x7F]);
}

#[test]
fn a_tpm_that_breaks_at_any_moment_gives_an_error() {
    let mut desk = Desk::new("breaks");
    for person in 1..=3 {
        assert_eq!(desk.ask(1, &make("example.org", &[person], &[]))[0], 0);
    }
    let wishes = [
        make("other.example", &[1], &[]),
        sign_in("example.org", &[], false),
        sign_in("example.org", &[], true),
    ];
    for wish in wishes {
        let before = desk.list();
        let mut commands = 0;
        loop {
            desk.commands.store(commands, Ordering::Relaxed);
            let answer = desk.ask(1, &wish);
            if answer[0] == 0 {
                break;
            }
            assert_eq!(answer, [0x7F]);
            assert_eq!(desk.list(), before);
            commands += 1;
            assert!(commands < 30, "it never works");
        }
        assert!(commands > 3, "{commands}");
    }
    desk.commands.store(ALWAYS, Ordering::Relaxed);
    desk.ask(1, &sign_in("example.org", &[], false));
    desk.commands.store(1, Ordering::Relaxed);
    assert_eq!(desk.ask(1, &[8]), [0x7F]);
}
