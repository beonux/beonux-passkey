// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Asks the person in front of the screen, to try the policy by hand:
//! `ask WEBSITE [SECONDS]`. Without an answer the question goes away again.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_passkey::person::{About, Asking, Bus, Question};
use std::io;
use std::time::{Duration, Instant};

fn main() -> io::Result<()> {
    let mut words = std::env::args().skip(1);
    let website = words.next().unwrap_or_else(|| "example.org".to_owned());
    let about = About {
        website,
        ..About::default()
    };
    let seconds = words
        .next()
        .and_then(|word| word.parse().ok())
        .unwrap_or(60);
    let bus = Bus::default();
    let Some(person) = bus.person()? else {
        println!("nobody is there");
        return Ok(());
    };
    let mut asking = bus.ask(&person, Question::SignIn, &about)?;
    let end = Instant::now() + Duration::from_secs(seconds);
    println!("{}: {}", person.owner, wait(&mut asking, &bus, end)?);
    Ok(())
}

fn wait(asking: &mut Asking, bus: &Bus, end: Instant) -> io::Result<&'static str> {
    while Instant::now() < end {
        match asking.answer(bus)? {
            Some(true) => return Ok("yes"),
            Some(false) => return Ok("no"),
            None if !asking.present(bus)? => return Ok("went away"),
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    Ok("no answer")
}
