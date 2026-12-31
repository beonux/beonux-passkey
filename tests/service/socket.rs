// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The socket of the page, its words, and the loop that serves it.

use crate::accounts::accounts;
use crate::desk::Desk;
use crate::make;
use crate::page::with;
use crate::run::{page, seat, serve};
use beonux_passkey::list::{Accounts, Kept, List, Store};
use beonux_passkey::page::peer::{owner, NOBODY};
use beonux_passkey::page::words::{answer, Answer, Request, Wanted};
use beonux_passkey::page::{receive, Order, MOST_OF_ONE};
use beonux_passkey::service::{run, Around};
use beonux_passkey::watch::Watch;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, iter, process, thread};

/// The account that runs the tests.
fn me() -> u32 {
    fs::metadata("/proc/self").expect("this program").uid()
}

fn says(stream: &UnixStream) -> String {
    let mut line = String::new();
    let mut reader = BufReader::with_capacity(1, stream);
    reader.read_line(&mut line).expect("a line");
    line
}

fn asks(path: &PathBuf, line: &str) -> UnixStream {
    let mut stream = UnixStream::connect(path).expect("the service listens");
    let time = Some(Duration::from_secs(20));
    stream.set_read_timeout(time).expect("a time limit");
    stream
        .write_all(line.as_bytes())
        .expect("it takes the line");
    stream
}

/// Listens for pages; the orders come out at the other end.
fn listening(name: &str) -> (PathBuf, Arc<Store>, Receiver<Order>) {
    let folder = env::temp_dir().join(format!("beonux-passkey-{}-{name}", process::id()));
    fs::create_dir_all(folder.join("lists")).expect("a folder");
    let people = Accounts::at(accounts(&folder, &[me()]));
    let store = Arc::new(Store::open(folder.join("lists"), people).expect("the folder"));
    let socket = UnixListener::bind(folder.join("page.sock")).expect("a socket");
    let (to, orders) = channel();
    let served = Arc::clone(&store);
    thread::spawn(move || {
        receive(&socket, &served, move |order| {
            to.send(order).unwrap_or_default();
        });
    });
    (folder, store, orders)
}

#[test]
fn a_page_lists_the_passkeys_of_its_own_account() {
    let (mut desk, _) = with("lists", &["one.example"]);
    let list = desk.list();
    let (folder, store, _orders) = listening("lists");
    let path = folder.join("page.sock");
    let stream = asks(&path, "list\n");
    assert_eq!(says(&stream), "passkeys 0\n");
    store.write(me(), &list).expect("the list is written");
    assert_eq!(says(&stream), "passkeys 1\n");
    let line = says(&stream);
    let parts: Vec<&str> = line.trim_end_matches('\n').split('\t').collect();
    assert_eq!(parts.len(), 5);
    assert_eq!(
        (parts[0].len(), parts[2], parts[3]),
        (64, "one.example", "anna")
    );
    fs::write(
        folder.join("lists").join(format!("{}.list", me())),
        "damaged",
    )
    .expect("a file");
    assert!(!store.erase(1).expect("nothing is there"));
    assert_eq!(says(&stream), "failed\n");
    drop(stream);
    desk.service.closed();
    fs::remove_dir_all(&folder).expect("the folder");
}

#[test]
fn a_page_orders_and_hears_the_answer() {
    let (folder, _store, orders) = listening("orders");
    let path = folder.join("page.sock");
    let next = || {
        orders
            .recv_timeout(Duration::from_secs(20))
            .expect("an order")
    };
    // One that goes without a word is no order.
    drop(UnixStream::connect(&path).expect("the service listens"));
    let id = "0123456789abcdef".repeat(4);
    let stream = asks(&path, &format!("remove {id}\n"));
    let order = next();
    assert_eq!(order.owner, me());
    assert!(matches!(
        order.wanted,
        Wanted::Remove([1, 0x23, .., 0xCD, 0xEF])
    ));
    thread::sleep(Duration::from_millis(250));
    order.say(Answer::Removed);
    assert_eq!(says(&stream), "removed\n");
    // The service ends without an answer.
    let stream = asks(&path, "keep earlier\n");
    let order = next();
    assert_eq!(order.wanted, Wanted::Adopt);
    drop(order);
    assert_eq!(says(&stream), "no\n");
    // The page goes away.
    drop(asks(&path, "erase earlier\n"));
    let order = next();
    assert_eq!(order.wanted, Wanted::Erase);
    let start = Instant::now();
    while !order.left.load(Ordering::Acquire) {
        assert!(start.elapsed() < Duration::from_secs(20), "it still waits");
        thread::sleep(Duration::from_millis(5));
    }
    order.say(Answer::Erased);
    // Only root may say that an account was removed.
    if me() != 0 {
        assert_eq!(says(&asks(&path, "forget 1000\n")), "?\n");
    }
    fs::remove_dir_all(&folder).expect("the folder");
}

#[test]
fn programs_that_leave_do_no_harm() {
    let folder = env::temp_dir().join(format!("beonux-passkey-{}-leave", process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let people = Accounts::at(accounts(&folder, &[me()]));
    let store = Arc::new(Store::open(folder.clone(), people).expect("the folder"));
    let path = folder.join("page.sock");
    let socket = UnixListener::bind(&path).expect("a socket");
    // They are gone before anyone looks: one without a word.
    drop(UnixStream::connect(&path).expect("the socket is there"));
    drop(asks(&path, "list\n"));
    drop(asks(&path, "nothing\n"));
    let listens = thread::spawn(move || receive(&socket, &store, drop));
    assert_eq!(says(&asks(&path, "nothing\n")), "?\n");
    assert!(!listens.is_finished());
    // What is no socket belongs to nobody.
    let null = fs::File::open("/dev/null").expect("a file");
    assert_eq!(owner(&UnixStream::from(OwnedFd::from(null))), NOBODY);
    fs::remove_dir_all(&folder).expect("the folder");
}

#[test]
fn one_account_cannot_take_all_connections() {
    let (folder, _store, _orders) = listening("many");
    let path = folder.join("page.sock");
    let open: Vec<UnixStream> = (0..MOST_OF_ONE).map(|_| asks(&path, "list\n")).collect();
    assert!(open.iter().all(|stream| says(stream) == "passkeys 0\n"));
    let mut more = UnixStream::connect(&path).expect("the service listens");
    let mut said = String::new();
    let time = Some(Duration::from_secs(5));
    more.set_read_timeout(time).expect("a time limit");
    // It closes at once: the words may not even arrive.
    more.write_all(b"list\n").unwrap_or_default();
    more.read_to_string(&mut said).unwrap_or_default();
    assert_eq!(said, "");
    drop(open);
    // Room again, once the others are seen to be gone.
    let start = Instant::now();
    loop {
        let mut again = UnixStream::connect(&path).expect("the service listens");
        let mut answer = [0; 11];
        let asked = again.write_all(b"list\n");
        if asked.and_then(|()| again.read_exact(&mut answer)).is_ok() {
            assert_eq!(&answer, b"passkeys 0\n");
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no room");
        thread::sleep(Duration::from_millis(20));
    }
    fs::remove_dir_all(&folder).expect("the folder");
}

/// The folder of a service that [`serve`] runs.
fn folder(name: &str) -> PathBuf {
    let id = process::id();
    env::temp_dir().join(format!("beonux-passkey-{id}-bus-service-{name}"))
}

/// Puts a new file in the place of the old one, as Linux programs do.
fn replace(file: &PathBuf, text: &str) {
    let new = file.with_extension("replacing");
    fs::write(&new, text).expect("a file");
    fs::rename(&new, file).expect("the new file");
}

#[test]
fn the_loop_serves_the_page() {
    let (linux, running) = serve("page", usize::MAX);
    linux.heard();
    linux.send(2, &[0; 8]);
    assert_eq!(says(&asks(&page("page"), "nothing\n")), "?\n");
    // Passkeys from before the home of this account was made.
    let (folder, me) = (folder("page"), me());
    let other = me + 1;
    accounts(&folder, &[me, other]);
    let list = [vec![0; 12], List::default().write()].concat();
    for owner in [me, other] {
        let file = folder.join(format!("lists/{owner}.list"));
        fs::write(file, &list).expect("a list");
    }
    let person = format!("(uo) {me} \"/\"\ns \"user\"\nb false");
    fs::write(folder.join("session"), person).expect("the person");
    assert_eq!(says(&asks(&page("page"), "list\n")), "earlier\n");
    // Another person comes to the screen while the question is there.
    fs::write(folder.join("wait"), "").expect("they do not answer");
    let stream = asks(&page("page"), "keep earlier\n");
    thread::sleep(Duration::from_millis(500));
    replace(&seat("page"), "2");
    assert_eq!(says(&stream), "away\n");
    // An account is removed. It is not that of the tests: they may run as
    // root, whose account always stays.
    let file = folder.join(format!("lists/{other}.list"));
    replace(&folder.join("passwd"), "root:x:0:0::/root:/bin/sh\n");
    let start = Instant::now();
    while file.exists() {
        assert!(start.elapsed() < Duration::from_secs(20), "the list stays");
        thread::sleep(Duration::from_millis(20));
    }
    fs::remove_file(seat("page")).expect("the file");
    let error = running.join().expect("no panic").expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn a_program_that_never_stops_holds_up_nobody() {
    let desk = Desk::new("flood");
    let message = |packet: &[u8]| {
        let kind = 6_u32.to_ne_bytes();
        [&kind[..], &[0], packet, &[0; 4034]].concat()
    };
    let wish = make("one.example", &[1], &[]);
    let wish: Vec<_> = Desk::packets(1, 0x90, &wish)
        .iter()
        .map(|packet| message(packet))
        .collect();
    let started = 2_u32.to_ne_bytes().to_vec();
    let hello = message(&Desk::packets(u32::MAX, 0x86, &[0; 8])[0]);
    // Linux always has one more message, at once.
    let mut all = iter::once(started).chain(wish).chain(iter::repeat(hello));
    let hear = Box::new(move |space: &mut [u8]| {
        let next = all.next().expect("one more");
        space[..next.len()].copy_from_slice(&next);
        Ok(next.len())
    });
    fs::write(seat("flood"), "1").expect("a file");
    let around = Around {
        hear,
        page: UnixListener::bind(page("flood")).expect("a socket"),
        seat: Watch::new(seat("flood")),
        accounts: Watch::new(desk.fake.folder.join("passwd")),
    };
    let start = Instant::now();
    let ended = run(desk.service, around, &mut |said| {
        // 12, the length, and the packet: the answer on channel 1.
        if said[0] == 12 && said[6..11] == [0, 0, 0, 1, 0x90] {
            return Err(ErrorKind::Interrupted.into());
        }
        // Slower than what arrives, so there is always something to read.
        thread::sleep(Duration::from_micros(200));
        let soon = start.elapsed() < Duration::from_secs(10);
        soon.then_some(()).ok_or_else(|| ErrorKind::TimedOut.into())
    });
    let error = ended.expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::Interrupted);
    for file in [seat("flood"), page("flood")] {
        fs::remove_file(file).expect("the file");
    }
}

#[test]
fn a_kept_list_is_shown_without_harm() {
    let (desk, _) = with("harm", &["one.example"]);
    let mut passkey = desk.list().all()[0].clone();
    passkey.made = 7;
    passkey.user.name = Some("a\nb\tc\u{202e}d é".to_owned());
    passkey.user.display_name = None;
    let mut list = List::default();
    list.add(passkey).expect("there is room");
    let said = answer(&Kept::Own(list));
    let mark = char::REPLACEMENT_CHARACTER;
    let end = format!("\t7\tone.example\ta{mark}b{mark}c{mark}d é\t\n");
    assert!(said.starts_with("passkeys 1\n") && said.ends_with(&end));
    assert_eq!(answer(&Kept::Earlier), "earlier\n");
}

#[test]
fn only_the_requests_of_a_page_are_read() {
    let id = "ab".repeat(32);
    let right = [
        ("list\n", Request::List),
        ("keep earlier\n", Request::Do(Wanted::Adopt)),
        ("erase earlier\n", Request::Do(Wanted::Erase)),
        ("forget 1000\n", Request::Do(Wanted::Forget(1000))),
        (
            &format!("remove {id}\n"),
            Request::Do(Wanted::Remove([0xAB; 32])),
        ),
    ];
    for (line, request) in right {
        assert_eq!(Request::read(line.as_bytes()), Some(request));
    }
    for wrong in [
        "",
        "\n",
        "list",
        "list \n",
        "list all\n",
        "keep\n",
        "erase later\n",
        "forget\n",
        "forget +1\n",
        "forget 4294967296\n",
        "remove\n",
        "remove abc\n",
        &format!("remove {}\n", "AB".repeat(32)),
        &format!("remove {}\n", "0g".repeat(32)),
        &format!("remove {}\n", "ab".repeat(31)),
    ] {
        assert_eq!(Request::read(wrong.as_bytes()), None, "{wrong}");
    }
    assert_eq!(Request::read(&[0xFF, b'\n']), None);
}

#[test]
fn each_answer_is_a_line() {
    let lines = [
        Answer::Kept,
        Answer::Erased,
        Answer::Forgotten,
        Answer::Away,
        Answer::Unknown,
        Answer::Busy,
    ];
    assert!(lines
        .map(Answer::line)
        .iter()
        .all(|line| line.ends_with('\n')));
}
