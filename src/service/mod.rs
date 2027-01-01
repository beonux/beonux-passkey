// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The service: it takes the packets of the browsers, asks the person, and
//! lets the TPM sign.
//!
//! [`Service`] gets the time from outside and opens no device, so each case
//! can be tested. [`run`] is the loop around it.

mod asked;
mod follows;
mod keys;
mod run;
pub mod uhid;
mod visit;

pub use asked::TO_ANSWER;
pub use run::{run, Around};

use crate::ctap::{answer, Refusal, Request};
use crate::hid::{Link, Packet, Task};
use crate::list::Store;
use crate::person::{About, Bus, Person, Question};
use crate::tpm::Tpm;
use asked::{Asked, Said};
use follows::follows;
use keys::{Failed, Keys, Rest, Wish};
use std::sync::Arc;
use std::time::{Duration, Instant};
use visit::Visit;

/// How often the service must be woken while something is open.
pub const STEP: Duration = Duration::from_millis(100);

/// How often it looks who is in front of the screen while nothing is open.
pub const REST: Duration = Duration::from_secs(2);

const TO_CONTINUE: Duration = Duration::from_millis(500);
const TO_CHOOSE: Duration = Duration::from_secs(30);
const TO_REPEAT: Duration = Duration::from_secs(2);

/// A request that waits for the person.
struct Open {
    sent: Sent,
    asked: Asked,
    wish: Wish,
}

/// A request as it arrived.
struct Sent {
    number: u64,
    channel: u32,
    message: Vec<u8>,
}

/// The other accounts of the last sign-in.
struct Others {
    channel: u32,
    person: Person,
    rest: Rest,
    since: Instant,
}

/// The security key in software.
pub struct Service {
    link: Link,
    bus: Bus,
    keys: Keys,
    open: Option<Open>,
    /// The number of a sign-in that has no passkey here, and since when. Another key may have one.
    elsewhere: Option<(u64, Instant)>,
    visit: Option<Visit>,
    others: Option<Others>,
    /// What the person said no to, and when.
    refused: Option<(Sent, Instant)>,
    heard: Instant,
}

impl Service {
    /// Uses these three; nothing is asked of them yet.
    #[must_use]
    pub fn new(tpm: Tpm, store: Arc<Store>, bus: Bus, now: Instant) -> Self {
        Self {
            link: Link::default(),
            bus,
            keys: Keys { tpm, store },
            open: None,
            elsewhere: None,
            visit: None,
            others: None,
            refused: None,
            heard: now,
        }
    }

    /// The lists that it keeps.
    #[must_use]
    pub fn store(&self) -> Arc<Store> {
        Arc::clone(&self.keys.store)
    }

    /// Takes a packet of a program, and gives the packets to send back.
    pub fn packet(&mut self, packet: &Packet, now: Instant) -> Vec<Packet> {
        let before = self.link.arrived();
        let reply = self.link.receive(packet);
        // Other programs that talk do not keep a stopped message alive.
        if self.link.arrived() != before {
            self.heard = now;
        }
        let mut out = reply.packets;
        out.extend(match reply.task {
            None => Vec::new(),
            Some(Task::Begin {
                number,
                channel,
                message,
            }) => {
                let sent = Sent {
                    number,
                    channel,
                    message,
                };
                self.begin(sent, now)
            }
            Some(Task::Cancel { number }) => self.end(number, Err(Refusal::Cancelled)),
            Some(Task::Forget { .. }) => {
                self.let_go();
                Vec::new()
            }
        });
        out
    }

    /// No program listens any more: nobody would hear an answer, so the
    /// question to the person ends too.
    pub fn closed(&mut self) {
        self.link = Link::default();
        self.let_go();
        self.others = None;
        self.refused = None;
    }

    /// How long it can wait for the next packet or [`step`](Self::step).
    #[must_use]
    pub fn rest(&self) -> Duration {
        let busy = self.waits() || self.visit.is_some() || self.link.arrived() > 0;
        if busy {
            STEP
        } else {
            REST
        }
    }

    /// Must be called after each [`rest`](Self::rest). Gives the packets to send.
    pub fn step(&mut self, now: Instant) -> Vec<Packet> {
        if now.duration_since(self.heard) > TO_CONTINUE {
            let stopped = self.link.expire();
            if !stopped.is_empty() {
                return stopped;
            }
        }
        if let Some((number, since)) = self.elsewhere {
            return self.still_elsewhere(number, now.duration_since(since));
        }
        let Some(mut open) = self.open.take() else {
            return Vec::new();
        };
        let number = open.sent.number;
        let said = open.asked.look(&self.bus, now);
        let answer = match said.map_err(failed) {
            Ok(Said::Nothing) => {
                self.open = Some(open);
                return self.link.waiting();
            }
            Ok(Said::Yes) => self.fulfil(open, now),
            Ok(Said::No | Said::Left) => {
                self.refused = Some((open.sent, now));
                Err(Refusal::OperationDenied)
            }
            Ok(Said::Late) => Err(Refusal::UserActionTimeout),
            Err(refusal) => Err(refusal),
        };
        self.end(number, answer)
    }

    /// Whether a request is open.
    fn waits(&self) -> bool {
        self.open.is_some() || self.elsewhere.is_some()
    }

    fn let_go(&mut self) {
        self.open = None;
        self.elsewhere = None;
    }

    /// A browser takes the first key that answers for the one that the person chose. So this one keeps quiet
    /// while they can touch another, and the browser ends the request.
    fn still_elsewhere(&mut self, number: u64, waited: Duration) -> Vec<Packet> {
        if waited > TO_ANSWER {
            return self.end(number, Err(Refusal::NoCredentials));
        }
        self.link.waiting()
    }

    fn end(&mut self, number: u64, answer: Result<Vec<u8>, Refusal>) -> Vec<Packet> {
        self.let_go();
        let message = answer.unwrap_or_else(Refusal::message);
        self.link.answer(number, &message)
    }

    /// Starts a request. Most are answered at once.
    fn begin(&mut self, sent: Sent, now: Instant) -> Vec<Packet> {
        let (others, number) = (self.others.take(), sent.number);
        let answer = match Request::read(&sent.message) {
            _ if self.repeats(&sent, now) => Err(Refusal::NotAllowed),
            Ok(Request::About) => Ok(answer::about()),
            Ok(Request::Next) => self.next(others, sent.channel, now),
            Ok(Request::Make(made)) => self.ask(sent, Wish::Make(made), now),
            Ok(Request::SignIn(asked)) => self.ask(sent, Wish::SignIn(asked), now),
            Err(refusal) => Err(refusal),
        };
        if self.waits() {
            return self.link.waiting();
        }
        self.end(number, answer)
    }

    /// Whether the person just said no to the same message. Firefox takes a no
    /// for a finger that was not recognised, and sends it again at once.
    fn repeats(&self, sent: &Sent, now: Instant) -> bool {
        self.refused.as_ref().is_some_and(|(before, since)| {
            let same = before.channel == sent.channel && before.message == sent.message;
            same && now.duration_since(*since) <= TO_REPEAT
        })
    }

    /// Asks the person, unless the answer is known without them.
    fn ask(&mut self, sent: Sent, wish: Wish, now: Instant) -> Result<Vec<u8>, Refusal> {
        let person = self.bus.person().map_err(failed)?;
        let person = person.ok_or(Refusal::NotAllowed)?;
        let known = self.keys.at_once(person.owner, &wish);
        if is_elsewhere(&wish, &known) {
            self.elsewhere = Some((sent.number, now));
            return Ok(Vec::new());
        }
        if let Some(answer) = known? {
            return Ok(answer);
        }
        // One question at a time: the person must know what a yes is for.
        if self.visit.is_some() {
            return Err(Refusal::NotAllowed);
        }
        let question = match &wish {
            Wish::Make(made) => (Question::Make, &made.website),
            Wish::SignIn(asked) => (Question::SignIn, &asked.website),
        };
        // No account: here a website asks, and its words stay out of the window.
        let about = About {
            website: question.1.clone(),
            ..About::default()
        };
        let asked = Asked::new(&self.bus, person, (question.0, &about), now).map_err(failed)?;
        self.open = Some(Open { sent, asked, wish });
        Ok(Vec::new())
    }

    /// Does what the person said yes to.
    fn fulfil(&mut self, open: Open, now: Instant) -> Result<Vec<u8>, Refusal> {
        let person = open.asked.person;
        let asked = match open.wish {
            Wish::Make(made) => return Ok(self.keys.make(person.owner, made)?),
            Wish::SignIn(asked) => asked,
        };
        let (answer, rest) = self.keys.sign_in(person.owner, &asked)?;
        self.others = rest.map(|rest| Others {
            channel: open.sent.channel,
            person,
            rest,
            since: now,
        });
        Ok(answer)
    }

    /// The next account of the last sign-in, for the same program and person.
    fn next(
        &mut self,
        others: Option<Others>,
        channel: u32,
        now: Instant,
    ) -> Result<Vec<u8>, Refusal> {
        let mut others = others.ok_or(Refusal::NotAllowed)?;
        let person = self.bus.person().map_err(failed)?;
        let same = person.as_ref() == Some(&others.person);
        let soon = now.duration_since(others.since) <= TO_CHOOSE;
        if !follows(others.channel == channel, same, soon) {
            return Err(Refusal::NotAllowed);
        }
        let answer = self.keys.next(&mut others.rest)?;
        others.since = now;
        self.others = Some(others);
        Ok(answer)
    }
}

/// Whether the person may have the passkey on another key. A browser that only looks gets its answer at once.
fn is_elsewhere<T>(wish: &Wish, known: &Result<T, Failed>) -> bool {
    let looks = matches!(wish, Wish::SignIn(asked) if asked.silent);
    !looks && matches!(known, Err(Failed::Refused(Refusal::NoCredentials)))
}

/// Says in the journal what went wrong. No website and no account is named.
fn failed(error: std::io::Error) -> Refusal {
    Failed::from(error).into()
}
