// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the page in System Settings orders.

use crate::accounts::{accounts, home};
use crate::desk::{joined, waits, Desk, NO};
use crate::{make, sign_in, YES};
use beonux_passkey::list::List;
use beonux_passkey::page::words::{Answer, Wanted};
use beonux_passkey::page::Order;
use beonux_passkey::service::{REST, STEP, TO_ANSWER};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{fs, thread};

/// An order as the socket passes it on.
fn order(owner: u32, wanted: Wanted) -> (Order, Receiver<Answer>, Arc<AtomicBool>) {
    let ((answer, answers), left) = (channel(), Arc::<AtomicBool>::default());
    let order = Order {
        owner,
        wanted,
        answer,
        left: Arc::clone(&left),
    };
    (order, answers, left)
}

/// The answer to an order of account 1000, once the person was asked.
fn done(desk: &mut Desk, wanted: Wanted) -> Answer {
    let (order, answers, _) = order(1000, wanted);
    desk.service.order(order, desk.now);
    settled(desk, &answers)
}

fn settled(desk: &mut Desk, answers: &Receiver<Answer>) -> Answer {
    let start = Instant::now();
    loop {
        match answers.try_recv() {
            Ok(answer) => return answer,
            Err(error) => assert_eq!(error, TryRecvError::Empty),
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no answer");
        thread::sleep(Duration::from_millis(5));
        desk.service.attend(desk.now);
    }
}

/// A desk whose person has a passkey for each website, and their numbers.
pub fn with(name: &str, websites: &[&str]) -> (Desk, Vec<[u8; 32]>) {
    let mut desk = Desk::new(name);
    for website in websites {
        assert_eq!(desk.ask(1, &make(website, &[1], &[]))[0], 0);
    }
    let ids = desk.list().all().iter().map(|one| one.id).collect();
    (desk, ids)
}

/// The home folder is a new one: the passkeys are those of an earlier account.
fn new_home(desk: &Desk) {
    let home = home(&desk.fake.folder, 1000);
    fs::remove_dir(&home).expect("the old home");
    thread::sleep(Duration::from_millis(20));
    fs::create_dir(&home).expect("a new home");
}

#[test]
fn a_passkey_is_removed_after_a_yes() {
    let (mut desk, ids) = with("remove", &["one.example", "two.example"]);
    desk.fake.set("answer", NO);
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::No);
    assert_eq!(desk.list().all().len(), 2);
    desk.fake.set("answer", YES);
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Removed);
    let said = fs::read_to_string(desk.fake.folder.join("said---")).expect("the question");
    assert!(said.contains("org.beonux.passkey.remove\n"));
    assert!(said.contains("one.example\naccount\n\nanna\n"));
    assert_eq!(desk.list().all()[0].id, ids[1]);
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Unknown);
    // There is nothing of an earlier account.
    assert_eq!(done(&mut desk, Wanted::Adopt), Answer::Unknown);
    assert_eq!(done(&mut desk, Wanted::Erase), Answer::Unknown);
    assert_eq!(desk.list().all().len(), 1);
}

/// A website that asks chose the name itself, so the window leaves it out.
#[test]
fn a_question_of_a_website_names_no_account() {
    let (desk, _) = with("unnamed", &["one.example"]);
    let said = fs::read_to_string(desk.fake.folder.join("said---")).expect("the question");
    assert!(said.contains("org.beonux.passkey.make\n"));
    assert!(said.contains("one.example\naccount\n\n1\n"));
}

#[test]
fn an_account_without_a_name_is_told_by_the_person() {
    let (mut desk, ids) = with("person-name", &["one.example"]);
    let mut passkey = desk.list().all()[0].clone();
    passkey.user.name = None;
    passkey.user.display_name = Some("Anna B".to_owned());
    let mut list = List::default();
    list.add(passkey).expect("there is room");
    desk.service.store().write(1000, &list).expect("a list");
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Removed);
    let said = fs::read_to_string(desk.fake.folder.join("said---")).expect("the question");
    assert!(said.contains("one.example\naccount\n\nAnna B\n"));
}

#[test]
fn only_the_person_at_the_screen_removes() {
    let (mut desk, ids) = with("away", &["one.example"]);
    let (other, answers, _) = order(1001, Wanted::Remove(ids[0]));
    desk.service.order(other, desk.now);
    assert_eq!(answers.try_recv(), Ok(Answer::Away));
    // They leave while the question is there: seen by the step, or at once.
    desk.fake.set("wait", "");
    let (first, answers, _) = order(1000, Wanted::Remove(ids[0]));
    desk.service.order(first, desk.now);
    assert_eq!(desk.service.rest(), STEP);
    desk.fake.set("seat", "(so) \"\" \"/\"");
    desk.service.attend(desk.now + Duration::from_secs(2));
    assert_eq!(answers.try_recv(), Ok(Answer::Away));
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Away);
    desk.fake.set("seat", crate::bus::SEAT);
    let (second, answers, _) = order(1000, Wanted::Remove(ids[0]));
    desk.service.order(second, desk.now);
    desk.service.moved();
    desk.service.moved();
    assert_eq!(answers.try_recv(), Ok(Answer::Away));
    assert_eq!(desk.service.rest(), REST);
    assert_eq!(desk.list().all().len(), 1);
}

#[test]
fn there_is_one_question_at_a_time() {
    let (mut desk, ids) = with("busy", &["one.example"]);
    desk.fake.set("wait", "");
    let (first, answers, left) = order(1000, Wanted::Remove(ids[0]));
    desk.service.order(first, desk.now);
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Busy);
    // A browser waits for nobody, and what needs no question still works.
    let wish = make("two.example", &[1], &[]);
    assert_eq!(joined(&desk.begin(1, &wish)), [0x30]);
    assert_eq!(
        joined(&desk.begin(1, &sign_in("one.example", &[], true)))[0],
        0
    );
    desk.service.closed();
    desk.service.attend(desk.now);
    assert_eq!(answers.try_recv(), Err(TryRecvError::Empty));
    // The page closes: its question goes, without an answer.
    left.store(true, Ordering::Release);
    desk.service.attend(desk.now);
    assert_eq!(answers.try_recv(), Err(TryRecvError::Disconnected));
    // And the page waits for no browser.
    let mut desk = Desk::new("busy-browser");
    desk.fake.set("wait", "");
    assert!(waits(&desk.begin(1, &wish)));
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Busy);
    // Too late is a no.
    desk.service.closed();
    let mut desk = with("late", &["one.example"]).0;
    let id = desk.list().all()[0].id;
    desk.fake.set("wait", "");
    let (late, answers, _) = order(1000, Wanted::Remove(id));
    desk.service.order(late, desk.now);
    desk.service.attend(desk.now + TO_ANSWER + STEP);
    assert_eq!(answers.try_recv(), Ok(Answer::No));
    assert_eq!(desk.list().all().len(), 1);
}

#[test]
fn passkeys_of_an_earlier_account_need_a_decision() {
    let (mut desk, ids) = with("earlier", &["one.example"]);
    desk.fake.set("wait", "");
    let waiting = desk.begin(1, &make("two.example", &[1], &[]));
    new_home(&desk);
    fs::remove_file(desk.fake.folder.join("wait")).expect("the person answers");
    assert_eq!(desk.finish(waiting), [0x30]);
    // Nothing is served, and no new one is made.
    assert_eq!(desk.ask(1, &sign_in("one.example", &[], true)), [0x2E]);
    assert!(waits(&desk.begin(1, &sign_in("one.example", &[], false))));
    assert_eq!(joined(&desk.send(1, 0x91, &[])), [0x2D]);
    assert_eq!(desk.ask(1, &make("two.example", &[1], &[])), [0x30]);
    assert_eq!(done(&mut desk, Wanted::Remove(ids[0])), Answer::Unknown);
    assert_eq!(done(&mut desk, Wanted::Adopt), Answer::Kept);
    assert_eq!(desk.list().all()[0].id, ids[0]);
    new_home(&desk);
    assert_eq!(done(&mut desk, Wanted::Erase), Answer::Erased);
    let said = fs::read_to_string(desk.fake.folder.join("said---")).expect("the question");
    assert!(said.contains("org.beonux.passkey.erase\n"));
    assert_eq!(desk.list(), List::default());
}

#[test]
fn a_yes_is_for_the_list_they_were_asked_about() {
    let (mut desk, _) = with("changed", &["one.example"]);
    let (old, away) = (home(&desk.fake.folder, 1000), desk.fake.folder.join("away"));
    fs::rename(&old, &away).expect("the old home");
    fs::create_dir(&old).expect("a new home");
    desk.fake.set("wait", "");
    let (erase, answers, _) = order(1000, Wanted::Erase);
    desk.service.order(erase, desk.now);
    // The home of the account is back before the yes: these are its own.
    fs::remove_dir(&old).expect("the new home");
    fs::rename(&away, &old).expect("the old home");
    fs::remove_file(desk.fake.folder.join("wait")).expect("the person answers");
    assert_eq!(settled(&mut desk, &answers), Answer::Unknown);
    assert_eq!(desk.list().all().len(), 1);
}

#[test]
fn what_breaks_is_said() {
    let (mut desk, ids) = with("broken", &["one.example"]);
    let remove = Wanted::Remove(ids[0]);
    desk.fake.set("answer", "strange");
    assert_eq!(done(&mut desk, remove), Answer::Failed);
    desk.fake.set("answer", YES);
    desk.fake.set("manager", "u 0");
    assert_eq!(done(&mut desk, remove), Answer::Failed);
    desk.fake.set("manager", "u 1057");
    desk.fake.set("seat", "strange");
    assert_eq!(done(&mut desk, remove), Answer::Failed);
    desk.fake.set("seat", crate::bus::SEAT);
    // The list cannot be written, and then not be read.
    let lists = desk.fake.folder.join("lists");
    fs::create_dir(lists.join("1000.new")).expect("in the way");
    assert_eq!(done(&mut desk, remove), Answer::Failed);
    assert_eq!(done(&mut desk, Wanted::Forget(1000)), Answer::Failed);
    fs::remove_dir(lists.join("1000.new")).expect("the folder");
    fs::write(lists.join("1000.list"), "damaged").expect("a file");
    assert_eq!(done(&mut desk, remove), Answer::Failed);
}

#[test]
fn a_removed_account_is_forgotten() {
    let (mut desk, _) = with("forget", &["one.example"]);
    let file = desk.fake.folder.join("lists/1000.list");
    // The accounts cannot be read: nothing is erased.
    desk.fake.set("passwd", "");
    desk.service.tidy();
    assert!(file.exists());
    // The program that removed the account says so.
    assert_eq!(done(&mut desk, Wanted::Forget(1000)), Answer::Forgotten);
    assert_eq!(done(&mut desk, Wanted::Forget(1000)), Answer::Unknown);
    assert!(!file.exists());
    // Or the list of accounts does.
    accounts(&desk.fake.folder, &[1000]);
    assert_eq!(desk.ask(1, &make("one.example", &[1], &[]))[0], 0);
    accounts(&desk.fake.folder, &[]);
    desk.service.tidy();
    assert!(!file.exists());
}
