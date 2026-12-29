// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The loop around the service, and the program. Two sockets stand in for
//! `/dev/uhid`: one message is one datagram, as one read is there.

use crate::desk::Desk;
use beonux_passkey::service::{run, uhid};
use std::io::{self, ErrorKind};
use std::os::unix::net::UnixDatagram;
use std::process::Command;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

/// Linux, as the service sees it.
struct Linux(UnixDatagram);

impl Linux {
    fn send(&self, kind: u32, rest: &[u8]) {
        let message = [&kind.to_ne_bytes()[..], rest].concat();
        self.0.send(&message).expect("the service listens");
    }

    fn heard(&self) -> Vec<u8> {
        let mut space = [0; 5000];
        let count = self.0.recv(&mut space).expect("the service speaks");
        space[..count].to_vec()
    }
}

/// Runs a service until it ends; `most` messages reach Linux.
fn serve(name: &'static str, most: usize) -> (Linux, thread::JoinHandle<io::Result<()>>) {
    let (linux, service) = UnixDatagram::pair().expect("two sockets");
    let time = Some(Duration::from_secs(20));
    linux.set_read_timeout(time).expect("a time limit");
    let hears = service.try_clone().expect("another handle");
    let running = thread::spawn(move || {
        let desk = Desk::new(name);
        let mut left = most;
        let hear = Box::new(move |space: &mut [u8]| hears.recv(space));
        run(desk.service, hear, &mut |message| {
            left = left.checked_sub(1).ok_or(ErrorKind::WriteZero)?;
            service.send(message).map(drop)
        })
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
    thread::sleep(Duration::from_millis(250));
    // An empty message is the end of a file: the device is gone.
    linux.0.send(&[]).expect("the service listens");
    let error = running.join().expect("no panic").expect_err("it ends");
    assert_eq!(error.kind(), ErrorKind::BrokenPipe);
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
    let folder = env::temp_dir().join(format!("beonux-passkey-{}-program", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let folder = folder.display().to_string();
    let run = |given: [&str; 3]| {
        let program = env!("CARGO_BIN_EXE_beonux-passkeyd");
        let out = Command::new(program).args(given).output();
        let out = out.expect("the program runs");
        assert!(!out.status.success());
        String::from_utf8(out.stderr).expect("a text")
    };
    // `/dev/null` takes everything and has nothing to say: a device that goes.
    assert!(run(["/dev/null", "/dev/null", &folder]).contains("BrokenPipe"));
    for missing in 0..3 {
        let mut given = ["/dev/null", "/dev/null", &folder];
        given[missing] = "/dev/null/nothing";
        assert!(run(given).contains("NotADirectory"));
    }
    assert!(run([&folder; 3]).contains("IsADirectory"));
    let program = Command::new(env!("CARGO_BIN_EXE_beonux-passkeyd")).output();
    let said = program.expect("the program runs").stderr;
    assert!(String::from_utf8_lossy(&said).contains("needs UHID TPM FOLDER"));
    fs::remove_dir_all(&folder).expect("the folder");
}
