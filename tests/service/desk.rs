// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A service with everything around it: a person, a TPM in software that can
//! break, a folder for the lists, and a clock.

use crate::accounts::accounts;
use crate::bus::Fake;
use crate::common::Swtpm;
use beonux_passkey::hid::Packet;
use beonux_passkey::list::{Accounts, Kept, List, Store};
use beonux_passkey::service::Service;
use beonux_passkey::tpm::Tpm;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{fs, thread};

pub const NO: &str = "(bba{ss}) false false 1 \"polkit.dismissed\" \"true\"";
pub const ALWAYS: usize = usize::MAX;

/// A line to the TPM that breaks after some commands. When it is whole again
/// it takes the keys out that stayed, as Linux does for `/dev/tpmrm0`.
struct Line {
    socket: UnixStream,
    left: Arc<AtomicUsize>,
    broke: bool,
}

impl Line {
    fn clean(&mut self) -> io::Result<()> {
        for number in 0..3 {
            let flush = [0x80, 1, 0, 0, 0, 14, 0, 0, 1, 0x65, 0x80, 0, 0, number];
            self.socket.write_all(&flush)?;
            self.socket.read_exact(&mut [0; 10])?;
        }
        Ok(())
    }
}

impl Read for Line {
    fn read(&mut self, space: &mut [u8]) -> io::Result<usize> {
        self.socket.read(space)
    }
}

impl Write for Line {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let left = self.left.load(Ordering::Relaxed);
        if left == 0 {
            self.broke = true;
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if left != ALWAYS {
            self.left.store(left - 1, Ordering::Relaxed);
        }
        if std::mem::take(&mut self.broke) {
            self.clean()?;
        }
        self.socket.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

/// Everything that a request needs, and the clock.
pub struct Desk {
    pub service: Service,
    pub fake: Fake,
    pub now: Instant,
    pub commands: Arc<AtomicUsize>,
    _swtpm: Swtpm,
}

impl Desk {
    pub fn new(name: &str) -> Self {
        let swtpm = Swtpm::start(&format!("service-{name}"));
        let commands = Arc::new(AtomicUsize::new(ALWAYS));
        let tpm = Tpm::new(Line {
            socket: swtpm.socket(),
            left: Arc::clone(&commands),
            broke: false,
        });
        let (fake, now) = (Fake::new(&format!("service-{name}")), Instant::now());
        fs::create_dir(fake.folder.join("lists")).expect("a folder");
        let people = Accounts::at(accounts(&fake.folder, &[1000, 1001]));
        let store = Store::open(fake.folder.join("lists"), people).expect("the folder");
        let service = Service::new(tpm, Arc::new(store), fake.bus.clone(), now);
        let mut desk = Self {
            service,
            fake,
            now,
            commands,
            _swtpm: swtpm,
        };
        for channel in 1..=2 {
            let hello = desk.send(u32::MAX, 0x86, &[0; 8]);
            assert_eq!(hello[0][18], channel);
        }
        desk
    }

    pub fn list(&self) -> List {
        match self.service.store().read(1000).expect("a list") {
            Kept::Own(list) => list,
            Kept::Earlier => panic!("a list of an earlier account"),
        }
    }

    pub fn packets(channel: u32, command: u8, data: &[u8]) -> Vec<Packet> {
        let count = (data.len() as u16).to_be_bytes();
        let (first, rest) = data.split_at(data.len().min(57));
        let packet = |head: &[u8], data: &[u8]| {
            let mut out = [&channel.to_be_bytes(), head, data].concat();
            out.resize(64, 0);
            out.try_into().expect("64 bytes")
        };
        let mut out = vec![packet(&[&[command][..], &count].concat(), first)];
        out.extend(
            (0..)
                .zip(rest.chunks(59))
                .map(|(at, part)| packet(&[at], part)),
        );
        out
    }

    pub fn send(&mut self, channel: u32, command: u8, data: &[u8]) -> Vec<Packet> {
        let packets = Self::packets(channel, command, data);
        let sent = packets
            .iter()
            .map(|packet| self.service.packet(packet, self.now));
        sent.flatten().collect()
    }

    /// The first answer to a message, which may be "still waiting".
    pub fn begin(&mut self, channel: u32, message: &[u8]) -> Vec<Packet> {
        self.send(channel, 0x90, message)
    }

    pub fn step(&mut self, after: Duration) -> Vec<Packet> {
        self.now += after;
        self.service.step(self.now)
    }

    /// The answer to a message, once it is there.
    pub fn ask(&mut self, channel: u32, message: &[u8]) -> Vec<u8> {
        let packets = self.begin(channel, message);
        self.finish(packets)
    }

    pub fn finish(&mut self, mut packets: Vec<Packet>) -> Vec<u8> {
        let start = Instant::now();
        while waits(&packets) {
            assert!(start.elapsed() < Duration::from_secs(20), "no answer");
            thread::sleep(Duration::from_millis(5));
            packets = self.step(Duration::ZERO);
        }
        joined(&packets)
    }
}

/// Whether these packets say "still waiting for the person".
pub fn waits(packets: &[Packet]) -> bool {
    packets.len() == 1 && packets[0][4..8] == [0xBB, 0, 1, 2]
}

/// The message in the packets of an answer.
pub fn joined(packets: &[Packet]) -> Vec<u8> {
    let first = packets.first().expect("an answer");
    assert_eq!(first[4], 0x90, "{first:x?}");
    let mut out = first[7..].to_vec();
    packets[1..]
        .iter()
        .for_each(|packet| out.extend(&packet[5..]));
    out.truncate(usize::from(first[5]) * 256 + usize::from(first[6]));
    out
}
