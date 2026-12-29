// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The loop around the service.

use super::uhid::{self, Event};
use super::Service;
use crate::person::Seat;
use std::io::{self, ErrorKind};
use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::Instant;

/// Reads one message of Linux into the space it gets.
pub type Hear = Box<dyn FnMut(&mut [u8]) -> io::Result<usize> + Send>;
/// Sends one message to Linux.
pub type Say<'a> = &'a mut dyn FnMut(&[u8]) -> io::Result<()>;

/// Shows the security key and serves it until the device is gone.
///
/// Linux takes the right to open the key from a person who leaves the screen,
/// but a program that has it open keeps it. So with each change of the `seat`
/// the key goes away, and a new one appears.
///
/// # Errors
///
/// Always ends with an error: there is no other way out.
pub fn run(service: Service, seat: Seat, hear: Hear, say: Say<'_>) -> io::Result<()> {
    say(&uhid::create())?;
    let (to, from) = sync_channel(64);
    thread::spawn(move || listen(hear, &to));
    let mut shown = Shown {
        service,
        seat,
        starting: true,
        stale: false,
    };
    loop {
        let event = match from.recv_timeout(shown.service.rest()) {
            Ok(message) => Some(uhid::event(&message)),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Err(ErrorKind::BrokenPipe.into()),
        };
        for message in shown.turn(event)? {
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

/// The security key that Linux shows now.
struct Shown {
    service: Service,
    seat: Seat,
    /// Linux has not said yet that it is there: what arrives was sent to the
    /// one before.
    starting: bool,
    /// Somebody else may have it open.
    stale: bool,
}

impl Shown {
    /// Takes one event, or `None` after a time without any. Gives what to say.
    fn turn(&mut self, event: Option<Event>) -> io::Result<Vec<Vec<u8>>> {
        self.stale |= self.seat.changed()?;
        self.starting &= event != Some(Event::Started);
        if self.starting {
            return Ok(Vec::new());
        }
        if self.stale {
            self.service.closed();
            (self.starting, self.stale) = (true, false);
            return Ok(vec![uhid::destroy(), uhid::create()]);
        }
        Ok(self.serve(event))
    }

    fn serve(&mut self, event: Option<Event>) -> Vec<Vec<u8>> {
        let packets = match event {
            Some(Event::Packet(packet)) => self.service.packet(&packet, Instant::now()),
            Some(Event::Answer(answer)) => return vec![answer],
            Some(Event::Closed) => {
                self.service.closed();
                Vec::new()
            }
            Some(Event::Started | Event::Other) => Vec::new(),
            None => self.service.step(Instant::now()),
        };
        packets.iter().map(uhid::input).collect()
    }
}
