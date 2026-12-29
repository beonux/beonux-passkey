// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The loop around the service.

use super::uhid::{self, Event};
use super::{Service, STEP};
use std::io::{self, ErrorKind};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::Instant;

/// Reads one message of Linux into the space it gets.
pub type Hear = Box<dyn FnMut(&mut [u8]) -> io::Result<usize> + Send>;
/// Sends one message to Linux.
pub type Say<'a> = &'a mut dyn FnMut(&[u8]) -> io::Result<()>;

/// Shows the security key and serves it until the device is gone.
///
/// # Errors
///
/// Always ends with an error: there is no other way out.
pub fn run(mut service: Service, hear: Hear, say: Say<'_>) -> io::Result<()> {
    say(&uhid::create())?;
    let (to, from) = sync_channel(64);
    thread::spawn(move || listen(hear, &to));
    loop {
        for message in turn(&mut service, &from)? {
            say(&message)?;
        }
    }
}

/// Passes the messages on until there are no more.
fn listen(mut hear: Hear, to: &SyncSender<Vec<u8>>) {
    let mut space = vec![0; uhid::LONGEST];
    while let Ok(count @ 1..) = hear(&mut space) {
        if to.send(space[..count].to_vec()).is_err() {
            break;
        }
    }
}

/// Waits for one message, or for a step of time. Gives what to say.
fn turn(service: &mut Service, from: &Receiver<Vec<u8>>) -> io::Result<Vec<Vec<u8>>> {
    let packets = match from.recv_timeout(STEP) {
        Ok(message) => match uhid::event(&message) {
            Event::Packet(packet) => service.packet(&packet, Instant::now()),
            Event::Answer(answer) => return Ok(vec![answer]),
            Event::Closed => {
                service.closed();
                Vec::new()
            }
            Event::Other => Vec::new(),
        },
        Err(RecvTimeoutError::Timeout) => service.step(Instant::now()),
        Err(RecvTimeoutError::Disconnected) => return Err(ErrorKind::BrokenPipe.into()),
    };
    Ok(packets.iter().map(uhid::input).collect())
}
