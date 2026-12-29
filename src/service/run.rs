// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The loop around the service.

use super::uhid::{self, Event};
use super::Service;
use crate::list::Store;
use crate::page::{self, Order};
use crate::watch::Watch;
use std::io::{self, ErrorKind};
use std::os::unix::net::UnixListener;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

/// Reads one message of Linux into the space it gets.
pub type Hear = Box<dyn FnMut(&mut [u8]) -> io::Result<usize> + Send>;
/// Sends one message to Linux.
pub type Say<'a> = &'a mut dyn FnMut(&[u8]) -> io::Result<()>;

/// What the service listens to and looks at.
pub struct Around {
    /// The device that shows the security key.
    pub hear: Hear,
    /// Where the page in System Settings connects.
    pub page: UnixListener,
    /// The file of logind that is a new one with each change of the person.
    pub seat: Watch,
    /// The file with the accounts.
    pub accounts: Watch,
}

/// What arrives from the threads that listen.
enum Input {
    Linux(Vec<u8>),
    Page(Order),
    /// One of them has nothing to listen to any more.
    End,
}

/// Shows the security key and serves it until the device is gone.
///
/// Linux takes the right to open the key from a person who leaves the screen,
/// but a program that has it open keeps it. So with each change of the seat
/// the key goes away, and a new one appears.
///
/// # Errors
///
/// Always ends with an error: there is no other way out.
pub fn run(service: Service, mut around: Around, say: Say<'_>) -> io::Result<()> {
    around.seat.changed()?;
    say(&uhid::create())?;
    let from = listeners(around.hear, around.page, service.store());
    let mut shown = Shown {
        service,
        seat: around.seat,
        accounts: around.accounts,
        starting: true,
        stale: false,
    };
    // Programs that never stop talking must not keep it from looking for the
    // answer of the person, so that has a time of its own.
    let mut due = Instant::now();
    loop {
        let input = next(&from, due);
        let looked = input.is_none();
        for message in shown.turn(input)? {
            say(&message)?;
        }
        let later = Instant::now() + shown.service.rest();
        due = if looked { later } else { due.min(later) };
    }
}

/// Starts the threads that listen, and gives what they hear.
fn listeners(hear: Hear, page: UnixListener, store: Arc<Store>) -> Receiver<Input> {
    let (to, from) = sync_channel(64);
    let (linux, orders) = (Ends(to.clone()), Ends(to.clone()));
    thread::spawn(move || listen(hear, &linux));
    thread::spawn(move || {
        let _ends = orders;
        let pass = move |order| to.send(Input::Page(order)).unwrap_or_default();
        page::receive(&page, &store, pass);
    });
    from
}

/// What arrives before it is time to look again.
fn next(from: &Receiver<Input>, due: Instant) -> Option<Input> {
    let left = due.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return None;
    }
    from.recv_timeout(left).ok()
}

/// Tells the loop when a thread that listens ends, however it ends.
struct Ends(SyncSender<Input>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.send(Input::End).unwrap_or_default();
    }
}

/// Passes the messages on until there are no more.
fn listen(mut hear: Hear, to: &Ends) {
    let mut space = vec![0; uhid::LONGEST];
    while let Ok(count @ 1..) = hear(&mut space) {
        if to.0.send(Input::Linux(space[..count].to_vec())).is_err() {
            break;
        }
    }
}

/// The security key that Linux shows now.
struct Shown {
    service: Service,
    seat: Watch,
    accounts: Watch,
    /// Linux has not said yet that it is there: what arrives was sent to the
    /// one before.
    starting: bool,
    /// Somebody else may have it open.
    stale: bool,
}

impl Shown {
    /// Takes what arrived, or `None` when it is time to look again. Gives
    /// what to say.
    fn turn(&mut self, input: Option<Input>) -> io::Result<Vec<Vec<u8>>> {
        if self.seat.changed()? {
            self.stale = true;
            self.service.moved();
        }
        // Without the file nobody is known to be gone.
        if self.accounts.changed().unwrap_or_default() {
            self.service.tidy();
        }
        let event = match input {
            None => {
                self.service.attend(Instant::now());
                None
            }
            Some(Input::Linux(message)) => Some(uhid::event(&message)),
            Some(Input::Page(order)) => {
                self.service.order(order, Instant::now());
                Some(Event::Other)
            }
            Some(Input::End) => return Err(ErrorKind::BrokenPipe.into()),
        };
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
