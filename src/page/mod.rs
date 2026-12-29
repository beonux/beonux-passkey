// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The page in System Settings: it lists the passkeys of the person and
//! removes them, through a local socket. `docs/PAGE.md` has the words.
//!
//! Each connection has a thread of its own, so a slow program holds up nobody
//! else. What changes a list is done by the service, one after the other.

pub mod peer;
pub mod words;

use crate::list::Store;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use words::{Answer, Request, Wanted};

/// How many connections one account can have.
pub const MOST_OF_ONE: usize = 4;
/// How many there can be in all.
pub const MOST: usize = 12;

const TO_SPEAK: Duration = Duration::from_secs(1);
const TO_LOOK: Duration = Duration::from_millis(250);

/// Something to ask the person about.
#[derive(Debug)]
pub struct Order {
    /// The account whose page it is.
    pub owner: u32,
    /// What it wants.
    pub wanted: Wanted,
    /// Takes the answer. Dropped without one, it means no.
    pub answer: Sender<Answer>,
    /// Whether the page is gone.
    pub left: Arc<AtomicBool>,
}

impl Order {
    /// Answers the page. It may be gone, which does no harm.
    pub fn say(&self, answer: Answer) {
        self.answer.send(answer).unwrap_or_default();
    }
}

/// The accounts that have a connection open, once for each.
type Guests = Arc<Mutex<Vec<u32>>>;

/// Takes connections until the socket is closed, and passes on what needs the
/// person.
pub fn receive(
    socket: &UnixListener,
    store: &Arc<Store>,
    pass: impl Fn(Order) + Clone + Send + 'static,
) {
    let guests = Guests::default();
    while let Ok((stream, _)) = socket.accept() {
        let Some(guest) = Guest::admit(&stream, &guests) else {
            continue;
        };
        let (store, pass) = (Arc::clone(store), pass.clone());
        let serve = move || guest.serve(stream, &store, pass).unwrap_or_default();
        // Without a thread to spare, the connection just closes.
        drop(thread::Builder::new().spawn(serve));
    }
}

/// One connection. It makes room again when it is dropped.
struct Guest {
    owner: u32,
    guests: Guests,
}

impl Guest {
    fn admit(stream: &UnixStream, guests: &Guests) -> Option<Self> {
        let owner = peer::owner(stream);
        let mut all = guests.lock().unwrap_or_else(PoisonError::into_inner);
        let mine = all.iter().filter(|guest| **guest == owner).count();
        if mine >= MOST_OF_ONE || all.len() >= MOST {
            return None;
        }
        all.push(owner);
        let guests = Arc::clone(guests);
        Some(Self { owner, guests })
    }

    fn serve(self, mut stream: UnixStream, store: &Store, pass: impl Fn(Order)) -> io::Result<()> {
        let limits = stream
            .set_read_timeout(Some(TO_SPEAK))
            .and_then(|()| stream.set_write_timeout(Some(TO_SPEAK)));
        let line = limits.and_then(|()| line(&mut stream))?;
        match Request::read(&line) {
            Some(Request::List) => self.list(&mut stream, store),
            Some(Request::Do(wanted)) if self.may(wanted) => self.order(&mut stream, wanted, pass),
            _ => stream.write_all(b"?\n"),
        }
    }

    /// Only root says that an account was removed.
    const fn may(&self, wanted: Wanted) -> bool {
        self.owner == 0 || !matches!(wanted, Wanted::Forget(_))
    }

    /// Writes the list now and after each change.
    fn list(&self, stream: &mut UnixStream, store: &Store) -> io::Result<()> {
        loop {
            let seen = store.changes();
            let kept = store.read(self.owner);
            let answer = kept.map_or_else(
                |_| Answer::Failed.line().to_owned(),
                |kept| words::answer(&kept),
            );
            stream.write_all(answer.as_bytes())?;
            while store.changes() == seen {
                if gone(stream) {
                    return Ok(());
                }
            }
        }
    }

    /// Lets the service ask the person, and waits for the answer or for the
    /// page to go away.
    fn order(
        &self,
        stream: &mut UnixStream,
        wanted: Wanted,
        pass: impl Fn(Order),
    ) -> io::Result<()> {
        let ((answer, answers), left) = (channel(), Arc::default());
        pass(Order {
            owner: self.owner,
            wanted,
            answer,
            left: Arc::clone(&left),
        });
        loop {
            let said = match answers.try_recv() {
                Ok(said) => said,
                Err(TryRecvError::Disconnected) => Answer::No,
                Err(TryRecvError::Empty) if gone(stream) => {
                    left.store(true, Ordering::Release);
                    return Ok(());
                }
                Err(TryRecvError::Empty) => continue,
            };
            return stream.write_all(said.line().as_bytes());
        }
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        let mut all = self.guests.lock().unwrap_or_else(PoisonError::into_inner);
        let place = all.iter().position(|guest| *guest == self.owner);
        place.map(|place| all.swap_remove(place));
    }
}

/// Reads up to the end of a line, or as much as a line can hold.
fn line(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut line = Vec::new();
    while line.last() != Some(&b'\n') && line.len() < words::LONGEST {
        let mut byte = [0];
        stream.read_exact(&mut byte)?;
        line.extend(byte);
    }
    Ok(line)
}

/// Waits a moment, and says whether the other end went away. A program that
/// speaks again counts as gone: there is nothing more to say.
fn gone(stream: &mut UnixStream) -> bool {
    let waited = |error: &io::Error| error.kind() == ErrorKind::WouldBlock;
    let limit = stream.set_read_timeout(Some(TO_LOOK));
    let read = limit.and_then(|()| stream.read(&mut [0]));
    !read.is_err_and(|error| waited(&error))
}
