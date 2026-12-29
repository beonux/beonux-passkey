// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the page in System Settings wants done.

use super::asked::{Asked, Said};
use super::{failed, Service};
use crate::list::{Kept, Store};
use crate::page::words::{Answer, Wanted};
use crate::page::Order;
use crate::person::{About, Question};
use std::io;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// An order that waits for the person.
pub struct Visit {
    order: Order,
    asked: Asked,
}

impl Service {
    /// Takes an order of the page. Its answer comes at once, or from
    /// [`attend`](Self::attend) once the person was asked.
    pub fn order(&mut self, order: Order, now: Instant) {
        match self.consider(&order, now) {
            Ok(asked) => self.visit = Some(Visit { order, asked }),
            Err(answer) => order.say(answer),
        }
    }

    /// Looks whether the person has answered the page. Must be called after
    /// each [`rest`](Self::rest).
    pub fn attend(&mut self, now: Instant) {
        let Some(mut visit) = self.visit.take() else {
            return;
        };
        if visit.order.left.load(Ordering::Acquire) {
            return;
        }
        let said = visit.asked.look(&self.bus, now);
        let answer = match said {
            Ok(Said::Nothing) => {
                self.visit = Some(visit);
                return;
            }
            Ok(Said::Yes) => self.grant(&visit.order),
            Ok(Said::No | Said::Late) => Answer::No,
            Ok(Said::Left) => Answer::Away,
            Err(error) => broken(error),
        };
        visit.order.say(answer);
    }

    /// Another person may be at the screen: the question to the last one goes
    /// away.
    pub fn moved(&mut self) {
        if let Some(visit) = self.visit.take() {
            visit.order.say(Answer::Away);
        }
    }

    /// Erases the lists of accounts that are gone. Call it when the accounts
    /// changed.
    pub fn tidy(&self) {
        if let Err(error) = self.keys.store.tidy() {
            broken(error);
        }
    }

    /// Does what needs no person, or asks them.
    fn consider(&self, order: &Order, now: Instant) -> Result<Asked, Answer> {
        if let Wanted::Forget(owner) = order.wanted {
            return Err(self.forget(owner));
        }
        if self.open.is_some() || self.visit.is_some() {
            return Err(Answer::Busy);
        }
        let person = self.bus.person().map_err(broken)?;
        let person = person.filter(|person| person.owner == order.owner);
        let person = person.ok_or(Answer::Away)?;
        let (question, about) = question(&self.keys.store, order)?;
        Asked::new(&self.bus, person, (question, &about), now).map_err(broken)
    }

    fn forget(&self, owner: u32) -> Answer {
        match self.keys.store.erase(owner) {
            Ok(true) => Answer::Forgotten,
            Ok(false) => Answer::Unknown,
            Err(error) => broken(error),
        }
    }

    /// Does what the person said yes to.
    fn grant(&self, order: &Order) -> Answer {
        let (store, owner) = (&self.keys.store, order.owner);
        // The list may be another one than when they were asked.
        if let Err(answer) = question(store, order) {
            return answer;
        }
        let done = match order.wanted {
            Wanted::Remove(id) => store.remove(owner, &id).map(|()| Answer::Removed),
            Wanted::Adopt => store.adopt(owner).map(|()| Answer::Kept),
            Wanted::Erase | Wanted::Forget(_) => store.erase(owner).map(|_| Answer::Erased),
        };
        done.unwrap_or_else(broken)
    }
}

/// What to ask, and about what, when there is such a thing.
fn question(store: &Store, order: &Order) -> Result<(Question, About), Answer> {
    match (order.wanted, store.read(order.owner).map_err(broken)?) {
        (Wanted::Remove(id), Kept::Own(list)) => {
            let passkey = list.all().iter().find(|passkey| passkey.id == id);
            let passkey = passkey.ok_or(Answer::Unknown)?;
            let user = &passkey.user;
            let account = user.name.as_ref().or(user.display_name.as_ref());
            let about = About {
                website: passkey.website.clone(),
                account: account.cloned().unwrap_or_default(),
            };
            Ok((Question::Remove, about))
        }
        (Wanted::Adopt, Kept::Earlier) => Ok((Question::Adopt, About::default())),
        (Wanted::Erase, Kept::Earlier) => Ok((Question::Erase, About::default())),
        _ => Err(Answer::Unknown),
    }
}

/// Says in the journal what went wrong.
fn broken(error: io::Error) -> Answer {
    let _ = failed(error);
    Answer::Failed
}
