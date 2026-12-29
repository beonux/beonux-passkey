// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The loop around the service, and the program. Two sockets stand in for
//! `/dev/uhid`: one message is one datagram, as one read is there.

use crate::accounts::accounts;
use crate::desk::Desk;
use beonux_passkey::service::{run, uhid, Around};
use beonux_passkey::watch::Watch;
use std::io::{self, ErrorKind};
use std::os::unix::net::{UnixDatagram, UnixListener};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

/// Linux, as the service sees it.
pub struct Linux(UnixDatagram);

impl Linux {
    pub fn send(&self, kind: u32, rest: &[u8]) {
        let message = [&kind.to_ne_bytes()[..], rest].concat();
        self.0.send(&message).expect("the service listens");
    }

    pub fn heard(&self) -> Vec<u8> {
        let mut space = [0; 5000];
        let count = self.0.recv(&mut space).expect("the service speaks");
        space[..count].to_vec()
    }
}

/// A file of logind that a test can change.
pub fn seat(name: &str) -> PathBuf {
    env::temp_dir().join(format!("beonux-passkey-{}-seat-{name}", process::id()))
}

/// The socket of the page.
pub fn page(name: &str) -> PathBuf {
    env::temp_dir().join(format!("beonux-passkey-{}-page-{name}", process::id()))
}

/// Runs a service until it ends; `most` messages reach Linux.
pub fn serve(name: &'static str, most: usize) -> (Linux, thread::JoinHandle<io::Result<()>>) {
    let (linux, service) = UnixDatagram::pair().expect("two sockets");
    let time = Some(Duration::from_secs(20));
    linux.set_read_timeout(time).expect("a time limit");
    fs::write(seat(name), "1").expect("a file");
    let hears = service.try_clone().expect("another handle");
    let listener = UnixListener::bind(page(name)).expect("a socket");
    let running = thread::spawn(move || {
        let desk = Desk::new(name);
        let passwd = desk.fake.folder.join("passwd");
        let mut left = most;
        let hear = Box::new(move |space: &mut [u8]| hears.recv(space));
        let around = Around {
            hear,
            page: listener,
            seat: Watch::new(seat(name)),
            accounts: Watch::new(passwd),
        };
        let ended = run(desk.service, around, &mut |message| {
            left = left.checked_sub(1).ok_or(ErrorKind::WriteZero)?;
            service.send(message).map(drop)
        });
        let _ = fs::remove_file(page(name));
        ended
    });
    (Linux(linux), running)
}

#[test]
fn linux_gets_a_security_key_that_answers() {
    let (linux, running) = serve("run", usize::MAX);
    let created = linux.heard();
    assert_eq!(
        (created.len(), &created[..4]),
        (4 + 276 + 34, &11_u32.to_ne_bytes()[..])
    );
    assert_eq!(&created[4..19], b"Beonux passkeys");
    assert_eq!(&created[260..264], [34, 0, 3, 0]);
    assert_eq!(&created[280..283], [0x06, 0xD0, 0xF1]);
    // Before it started, everything was for an earlier one.
    linux.send(9, &[6, 0, 0, 0, 0, 0]);
    // Started and opened: nothing to say.
    linux.send(2, &[0; 8]);
    linux.send(4, &[]);
    linux.send(5, &[]);
    // Asked for reports that do not exist.
    linux.send(9, &[7, 0, 0, 0, 0, 0]);
    assert_eq!(linux.heard(), [10, 0, 0, 0, 7, 0, 0, 0, 5, 0]);
    linux.send(13, &[8, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(linux.heard(), [14, 0, 0, 0, 8, 0, 0, 0, 5, 0]);
    // A packet on the line for everyone, with the number of the report.
    let mut packet = vec![0; 4099];
    packet[1..8].copy_from_slice(&[255, 255, 255, 255, 0x86, 0, 8]);
    linux.send(6, &packet);
    let answer = linux.heard();
    assert_eq!(
        (answer.len(), &answer[..6]),
        (70, &[12, 0, 0, 0, 64, 0][..])
    );
    assert_eq!(answer[6..13], [255, 255, 255, 255, 0x86, 0, 17]);
    // The first packet of a message whose rest never comes: given up in time.
    packet[1..8].copy_from_slice(&[0, 0, 0, 1, 0x90, 1, 0]);
    linux.send(6, &packet);
    assert_eq!(linux.heard()[6..14], [0, 0, 0, 1, 0xBF, 0, 1, 5]);
    // An empty message is the end of a file: the device is gone.
    linux.0.send(&[]).expect("the service listens");
    let error = running.join().expect("no panic").expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::BrokenPipe);
}

/// A greeting, as the first packet of a program.
fn hello(linux: &Linux) {
    let mut packet = vec![0; 4099];
    packet[1..8].copy_from_slice(&[255, 255, 255, 255, 0x86, 0, 8]);
    linux.send(6, &packet);
}

#[test]
fn another_person_at_the_screen_gets_a_new_security_key() {
    let (linux, running) = serve("switch", usize::MAX);
    let created = linux.heard();
    linux.send(2, &[0; 8]);
    hello(&linux);
    assert_eq!(linux.heard()[..4], [12, 0, 0, 0]);
    // logind puts a new file in the place of the old one.
    let new = seat("switch-new");
    fs::write(&new, "2").expect("a file");
    fs::rename(&new, seat("switch")).expect("the new file");
    hello(&linux);
    assert_eq!(linux.heard(), [1, 0, 0, 0]);
    assert_eq!(linux.heard(), created);
    // Still on the way from programs that had the old one open.
    hello(&linux);
    linux.send(3, &[]);
    // Again somebody else, before the new one is there.
    fs::write(&new, "3").expect("a file");
    fs::rename(&new, seat("switch")).expect("the new file");
    hello(&linux);
    linux.send(2, &[0; 8]);
    assert_eq!(linux.heard(), [1, 0, 0, 0]);
    assert_eq!(linux.heard(), created);
    hello(&linux);
    linux.send(2, &[0; 8]);
    hello(&linux);
    // The first channel of the newest key: nobody else was answered.
    let answer = linux.heard();
    assert_eq!((answer[0], answer[6 + 18]), (12, 1));
    // Without logind nobody is served.
    fs::remove_file(seat("switch")).expect("the file");
    hello(&linux);
    let error = running.join().expect("no panic").expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[test]
fn messages_that_are_cut_mean_nothing() {
    for message in [
        &[][..],
        &[6, 0],
        &[6, 0, 0, 0, 1],
        &[9, 0, 0, 0, 1],
        &[13, 0, 0, 0],
    ] {
        assert_eq!(uhid::event(message), uhid::Event::Other);
    }
}

#[test]
fn a_device_that_takes_nothing_ends_the_service() {
    let (_linux, running) = serve("silent", 0);
    let error = running.join().expect("no panic").expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::WriteZero);
    let (linux, running) = serve("later", 1);
    linux.heard();
    linux.send(2, &[0; 8]);
    linux.send(9, &[7, 0, 0, 0, 0, 0]);
    let error = running.join().expect("no panic").expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::WriteZero);
    // The thread that listens ends with the next message.
    let start = Instant::now();
    while linux.0.send(&[2, 0, 0, 0]).is_ok() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "it still listens"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_program_says_what_it_cannot_open() {
    let folder = env::temp_dir().join(format!("beonux-passkey-{}-program", process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let passwd = accounts(&folder, &[]).display().to_string();
    let socket = folder.join("page.sock").display().to_string();
    let folder = folder.display().to_string();
    let run = |given: [&str; 6]| {
        let program = env!("CARGO_BIN_EXE_beonux-passkeyd");
        let out = Command::new(program).args(given).output();
        let out = out.expect("the program runs");
        assert!(!out.status.success());
        let _ = fs::remove_file(&socket);
        String::from_utf8(out.stderr).expect("a text")
    };
    // `/dev/null` takes everything and has nothing to say: a device that goes.
    let null = "/dev/null";
    let right = [null, null, null, &passwd, &socket, &folder];
    assert!(run(right).contains("BrokenPipe"));
    // The list of accounts may be missing for a moment: nobody is served then.
    for missing in [0, 1, 2, 4, 5] {
        let mut given = right;
        given[missing] = "/dev/null/nothing";
        assert!(run(given).contains("NotADirectory"));
    }
    assert!(run([&folder; 6]).contains("IsADirectory"));
    let program = Command::new(env!("CARGO_BIN_EXE_beonux-passkeyd")).output();
    let said = program.expect("the program runs").stderr;
    let needs = "needs UHID TPM SEAT PASSWD SOCKET FOLDER";
    assert!(String::from_utf8_lossy(&said).contains(needs));
    fs::remove_dir_all(&folder).expect("the folder");
}
