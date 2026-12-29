// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The person in front of the screen, and the question to them.
//!
//! systemd-logind says who that is, and polkit asks for the password or the
//! fingerprint. Both are reached with `busctl`, a part of systemd, so this
//! program needs no library for D-Bus and sees no password.

mod confirmed;

use confirmed::confirmed;
use std::io::{self, ErrorKind, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// A person in front of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// The number of their account.
    pub owner: u32,
    /// Their session.
    pub session: String,
}

/// What the person is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// "Make a passkey for this website?"
    Make,
    /// "Sign in to this website?"
    SignIn,
    /// "Remove the passkey for this website?"
    Remove,
    /// "Use the passkeys of an earlier account?", for an administrator.
    Adopt,
    /// "Erase the passkeys of an earlier account?", for an administrator.
    Erase,
}

impl Question {
    /// The name of the action in `data/org.beonux.passkey.policy`.
    const fn action(self) -> &'static str {
        match self {
            Self::Make => "org.beonux.passkey.make",
            Self::SignIn => "org.beonux.passkey.sign-in",
            Self::Remove => "org.beonux.passkey.remove",
            Self::Adopt => "org.beonux.passkey.adopt",
            Self::Erase => "org.beonux.passkey.erase",
        }
    }
}

/// What a question is about. Both are empty when it names neither.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// The name of the website.
    pub website: String,
    /// The name of the account there.
    pub account: String,
}

/// The way to logind and polkit.
#[derive(Debug, Clone)]
pub struct Bus {
    busctl: PathBuf,
}

impl Default for Bus {
    fn default() -> Self {
        Self::with("/usr/bin/busctl".into())
    }
}

const LOGIND: &str = "org.freedesktop.login1";
const SEAT: &str = "/org/freedesktop/login1/seat/seat0";
const SYSTEMD: &str = "org.freedesktop.systemd1";
const POLKIT: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY: &str = "/org/freedesktop/PolicyKit1/Authority";
const LET_IT_ASK: &str = "1";
const NO_NAME_TO_CANCEL_BY: &str = "";

impl Bus {
    /// Uses the program `busctl` at this place.
    #[must_use]
    pub const fn with(busctl: PathBuf) -> Self {
        Self { busctl }
    }

    /// Who is in front of the screen now. Nobody is, while the sign-in screen
    /// is shown.
    ///
    /// # Errors
    ///
    /// Fails when logind does not answer, or not as expected.
    pub fn person(&self) -> io::Result<Option<Person>> {
        let seat = self.get(LOGIND, SEAT, "Seat", &["ActiveSession"])?;
        let (session, path) = two_texts(&seat).ok_or(ErrorKind::InvalidData)?;
        if session.is_empty() {
            return Ok(None);
        }
        let about = self.get(LOGIND, path, "Session", &["User", "Class", "Remote"])?;
        let (owner, usual) = session_of(&about).ok_or(ErrorKind::InvalidData)?;
        let session = session.to_owned();
        Ok(usual.then_some(Person { owner, session }))
    }

    /// Asks `person` a question, and does not wait for the answer.
    ///
    /// A website chooses the name of the account. A name that could look like
    /// a part of the window is left out.
    ///
    /// # Errors
    ///
    /// Fails when the question cannot be asked.
    pub fn ask(&self, person: &Person, question: Question, about: &About) -> io::Result<Asking> {
        // polkit is asked about the systemd of the person, a process that is
        // there as long as they are signed in, and finds their session.
        let (process, owner) = (self.manager(person.owner)?, person.owner.to_string());
        let subject = [
            "pid",
            "u",
            &process,
            "start-time",
            "t",
            "0",
            "uid",
            "i",
            &owner,
        ];
        // The line breaks come from here: a policy file cannot hold one.
        let account = own_line(&about.account);
        let website = ["website", &about.website];
        let program = self
            .command()
            .args(["--timeout=infinity", "--", "call", POLKIT, AUTHORITY])
            .args(["org.freedesktop.PolicyKit1.Authority", "CheckAuthorization"])
            .arg("(sa{sv})sa{ss}us")
            .args(["unix-process", "3"])
            .args(subject)
            .arg(question.action())
            .args(["3", "line", "\n"])
            .args(website)
            .args(["account", &account])
            .args([LET_IT_ASK, NO_NAME_TO_CANCEL_BY])
            .spawn()?;
        let person = person.clone();
        Ok(Asking { program, person })
    }

    /// The number of the process that is the systemd of a person.
    fn manager(&self, owner: u32) -> io::Result<String> {
        let path = format!("/org/freedesktop/systemd1/unit/user_40{owner}_2eservice");
        let said = self.get(SYSTEMD, &path, "Service", &["MainPID"])?;
        let process = said.trim_end().strip_prefix("u ");
        let there = process.filter(|process| *process != "0");
        there
            .map(str::to_owned)
            .ok_or_else(|| ErrorKind::NotFound.into())
    }

    fn get(&self, from: &str, path: &str, kind: &str, names: &[&str]) -> io::Result<String> {
        let kind = format!("{from}.{kind}");
        let out = self
            .command()
            .args(["--", "get-property", from, path, &kind])
            .args(names)
            .output()?;
        if out.status.success() {
            String::from_utf8(out.stdout).map_err(|_| ErrorKind::InvalidData.into())
        } else {
            Err(ErrorKind::NotConnected.into())
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.busctl);
        command.env_clear().arg("--system");
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        command
    }
}

/// A question that is on the screen. It goes away when this is dropped.
#[derive(Debug)]
pub struct Asking {
    program: Child,
    person: Person,
}

impl Asking {
    /// Whether the person said yes; `None` while they have not answered.
    ///
    /// A yes counts only when the same person is still in front of the
    /// screen. Ask no more after an answer.
    ///
    /// # Errors
    ///
    /// Fails when the answer cannot be read, which is no yes.
    pub fn answer(&mut self, bus: &Bus) -> io::Result<Option<bool>> {
        let Some(status) = self.program.try_wait().unwrap_or_default() else {
            return Ok(None);
        };
        let mut said = String::new();
        let out = self.program.stdout.as_mut();
        out.map_or(Ok(0), |out| out.read_to_string(&mut said))?;
        if !status.success() {
            return Err(ErrorKind::NotConnected.into());
        }
        let (allowed, open) = two_answers(&said).ok_or(ErrorKind::InvalidData)?;
        let present = self.present(bus)?;
        Ok(Some(confirmed(allowed, open, present)))
    }

    /// Whether the person who was asked is still in front of the screen. When
    /// not, drop the question.
    ///
    /// # Errors
    ///
    /// Fails when logind does not answer.
    pub fn present(&self, bus: &Bus) -> io::Result<bool> {
        Ok(bus.person()?.as_ref() == Some(&self.person))
    }
}

impl Drop for Asking {
    /// polkit takes the question away when the program that asked is gone.
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// The name of an account on a line of its own, or nothing when it holds more
/// than letters, digits, single spaces and the signs of an address.
fn own_line(name: &str) -> String {
    let usual = |letter: char| letter.is_alphanumeric() || " .@_+-'".contains(letter);
    let tidy = name.trim() == name && !name.contains("  ");
    if name.is_empty() || !tidy || !name.chars().all(usual) {
        return String::new();
    }
    format!("\n{name}")
}

/// Reads `(so) "7" "/org/freedesktop/login1/session/_37"`.
fn two_texts(said: &str) -> Option<(&str, &str)> {
    let (first, rest) = said.strip_prefix("(so) \"")?.split_once('"')?;
    let (second, _) = rest.strip_prefix(" \"")?.split_once('"')?;
    Some((first, second))
}

/// Reads the number of the account and whether the session is a usual one: of
/// a person, not of the sign-in screen, and not from another computer.
fn session_of(said: &str) -> Option<(u32, bool)> {
    let mut lines = said.lines();
    let (user, _) = lines.next()?.strip_prefix("(uo) ")?.split_once(' ')?;
    let class = lines.next()?.strip_prefix("s ")?;
    let here = lines.next()? == "b false";
    Some((user.parse().ok()?, class.starts_with("\"user") && here))
}

/// Reads `(bba{ss}) true false 0`.
fn two_answers(said: &str) -> Option<(bool, bool)> {
    let mut parts = said.strip_prefix("(bba{ss}) ")?.split_whitespace();
    let mut next = || parts.next()?.parse().ok();
    Some((next()?, next()?))
}
