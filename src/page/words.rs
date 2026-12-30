// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What the page and the service say to each other: lines of text.

use crate::list::{Kept, List};
use std::fmt::Write;

/// The longest line of a page: `remove`, a space, a number and the end.
pub const LONGEST: usize = 7 + 64 + 1;

/// What a page can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// The passkeys, now and after each change.
    List,
    /// Something that changes a list.
    Do(Wanted),
}

/// What changes a list. All but the last need a yes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// Remove the passkey with this number.
    Remove([u8; 32]),
    /// Use the passkeys of an earlier account.
    Adopt,
    /// Erase the passkeys of an earlier account.
    Erase,
    /// Erase everything of this account, which was removed. For root only.
    Forget(u32),
}

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The passkey is gone.
    Removed,
    /// The passkeys of the earlier account are those of this one now.
    Kept,
    /// The passkeys of the earlier account are gone.
    Erased,
    /// Everything of the removed account is gone.
    Forgotten,
    /// The person said no, or nothing.
    No,
    /// The person of this page is not at the screen.
    Away,
    /// There is no such thing.
    Unknown,
    /// Another question is on the screen.
    Busy,
    /// Something broke; the journal says what.
    Failed,
}

impl Answer {
    /// The line for the page.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Removed => "removed\n",
            Self::Kept => "kept\n",
            Self::Erased => "erased\n",
            Self::Forgotten => "forgotten\n",
            Self::No => "no\n",
            Self::Away => "away\n",
            Self::Unknown => "unknown\n",
            Self::Busy => "busy\n",
            Self::Failed => "failed\n",
        }
    }
}

impl Request {
    /// Reads a line, which ends with a line break. Nothing else is accepted.
    #[must_use]
    pub fn read(line: &[u8]) -> Option<Self> {
        match std::str::from_utf8(line).ok()?.strip_suffix('\n')? {
            "list" => Some(Self::List),
            "keep earlier" => Some(Self::Do(Wanted::Adopt)),
            "erase earlier" => Some(Self::Do(Wanted::Erase)),
            other => numbered(other).map(Self::Do),
        }
    }
}

/// Reads the requests that hold a number.
fn numbered(line: &str) -> Option<Wanted> {
    match line.split_once(' ')? {
        ("remove", id) => number(id).map(Wanted::Remove),
        ("forget", owner) => account(owner).map(Wanted::Forget),
        _ => None,
    }
}

/// Reads the number of an account: digits only, for `parse` takes a plus too.
fn account(text: &str) -> Option<u32> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok())?
}

/// Reads 64 small hexadecimal digits.
fn number(text: &str) -> Option<[u8; 32]> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let pairs = text.as_bytes().chunks_exact(2);
    if !pairs.remainder().is_empty() {
        return None;
    }
    let byte = |pair: &[u8]| Some(digit(pair[0])? << 4 | digit(pair[1])?);
    let bytes: Option<Vec<u8>> = pairs.map(byte).collect();
    bytes?.try_into().ok()
}

/// The answer to `list`. For the passkeys of an earlier account it says only
/// that there are some.
#[must_use]
pub fn answer(kept: &Kept) -> String {
    match kept {
        Kept::Own(list) => own(list),
        Kept::Earlier => "earlier\n".to_owned(),
    }
}

fn own(list: &List) -> String {
    let mut out = format!("passkeys {}\n", list.all().len());
    for passkey in list.all().iter().rev() {
        for byte in passkey.id {
            let _ = write!(out, "{byte:02x}");
        }
        let _ = write!(out, "\t{}", passkey.made);
        let (website, user) = (Some(&passkey.website), &passkey.user);
        for text in [website, user.name.as_ref(), user.display_name.as_ref()] {
            out.push('\t');
            out.extend(text.into_iter().flat_map(|text| text.chars()).map(harmless));
        }
        out.push('\n');
    }
    out
}

/// Websites choose these texts. A line break would look like another passkey,
/// and a turn of the direction would show another text than the one here.
const fn harmless(letter: char) -> char {
    match letter {
        '\0'..=' ' if letter != ' ' => char::REPLACEMENT_CHARACTER,
        '\u{7f}'..='\u{9f}'
        | '\u{61c}'
        | '\u{200e}'
        | '\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2066}'..='\u{2069}' => char::REPLACEMENT_CHARACTER,
        letter => letter,
    }
}
