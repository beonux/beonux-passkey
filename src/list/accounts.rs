// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The accounts of this computer, as `/etc/passwd` names them.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// When a folder was made: seconds since 1970, and the parts of a second.
pub type Made = (u64, u32);

/// The file with the accounts.
#[derive(Debug)]
pub struct Accounts {
    file: PathBuf,
}

impl Accounts {
    /// The accounts in `file`, which is read anew each time.
    #[must_use]
    pub const fn at(file: PathBuf) -> Self {
        Self { file }
    }

    /// The numbers of all accounts, each with its home folder.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, when a line is cut, and when root
    /// is not in it: then it is not known who has an account.
    pub fn all(&self) -> io::Result<Vec<(u32, PathBuf)>> {
        let bytes = fs::read(&self.file)?;
        let text = String::from_utf8_lossy(&bytes);
        let accounts: Option<Vec<_>> = text.lines().map(account).collect();
        accounts
            .filter(|all| text.ends_with('\n') && all.iter().any(|(number, _)| *number == 0))
            .ok_or_else(|| ErrorKind::InvalidData.into())
    }

    /// When the home folder of an account was made. It tells an account from
    /// an earlier one with the same number.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account, or no such folder.
    pub fn home(&self, owner: u32) -> io::Result<Made> {
        let all = self.all()?;
        let mine = all.iter().find(|(number, _)| *number == owner);
        let (_, home) = mine.ok_or(ErrorKind::NotFound)?;
        made(home)
    }
}

/// Reads `anna:x:1000:1000:Anna:/home/anna:/bin/bash`.
fn account(line: &str) -> Option<(u32, PathBuf)> {
    let parts: Vec<&str> = line.split(':').collect();
    let [_, _, number, _, _, home, _] = parts[..] else {
        return None;
    };
    Some((number.parse().ok()?, home.into()))
}

fn made(folder: &Path) -> io::Result<Made> {
    let made = folder.metadata().and_then(|about| about.created())?;
    // A folder from before 1970 counts as one from 1970.
    let since = made.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok((since.as_secs(), since.subsec_nanos()))
}
