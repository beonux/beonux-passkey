// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A question that is on the screen, for a browser or for the page.

use crate::person::{About, Asking, Bus, Person, Question};
use std::io;
use std::time::{Duration, Instant};

/// How long a question stays on the screen.
pub const TO_ANSWER: Duration = Duration::from_secs(60);
const TO_LOOK: Duration = Duration::from_secs(1);

/// The question, and who is asked.
pub struct Asked {
    /// Only their yes counts.
    pub person: Person,
    asking: Asking,
    since: Instant,
    looked: Instant,
}

/// What came of the question so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// They have not answered.
    Nothing,
    /// The person who was asked said yes, and is still there.
    Yes,
    /// They said no.
    No,
    /// They left the screen.
    Left,
    /// It took too long.
    Late,
}

impl Asked {
    /// Puts the question on the screen.
    pub fn new(
        bus: &Bus,
        person: Person,
        question: (Question, &About),
        now: Instant,
    ) -> io::Result<Self> {
        let asking = bus.ask(&person, question.0, question.1)?;
        let (since, looked) = (now, now);
        Ok(Self {
            person,
            asking,
            since,
            looked,
        })
    }

    /// Looks for an answer. Ask no more after one.
    pub fn look(&mut self, bus: &Bus, now: Instant) -> io::Result<Said> {
        match self.asking.answer(bus)? {
            Some(true) => return Ok(Said::Yes),
            Some(false) => return Ok(Said::No),
            None => {}
        }
        if now.duration_since(self.since) > TO_ANSWER {
            return Ok(Said::Late);
        }
        if now.duration_since(self.looked) > TO_LOOK {
            self.looked = now;
            if !self.asking.present(bus)? {
                return Ok(Said::Left);
            }
        }
        Ok(Said::Nothing)
    }
}
