// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where the lists are kept: one file for each account, in a folder that only
//! the service can open. In front of the list stands when the home folder of
//! the account was made.

use super::accounts::{Accounts, Made};
use super::gone::gone;
use super::List;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// The folder with the lists.
#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    open: File,
    accounts: Accounts,
    changes: AtomicU64,
}

/// What is kept for the number of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// The passkeys of this account; none at first.
    Own(List),
    /// Passkeys from before the home folder of this account was made. They
    /// may be those of an earlier account with the same number, or the folder
    /// came from a backup.
    Earlier,
}

impl Store {
    /// Uses `folder`, which must be there and belong to the service alone.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be opened.
    pub fn open(folder: PathBuf, accounts: Accounts) -> io::Result<Self> {
        let open = File::open(&folder)?;
        let changes = AtomicU64::new(0);
        Ok(Self {
            folder,
            open,
            accounts,
            changes,
        })
    }

    /// A number that is another one after each change.
    #[must_use]
    pub fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    /// What is kept for the account with the number `owner`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account, when its home folder is not
    /// there, and when the file cannot be read or is damaged. It is never
    /// taken for an empty list, for the next passkey would then erase the
    /// others.
    pub fn read(&self, owner: u32) -> io::Result<Kept> {
        let home = self.accounts.home(owner)?;
        let kept = self.load(owner)?;
        Ok(match kept {
            None => Kept::Own(List::default()),
            Some((made, list)) if made == home => Kept::Own(list),
            Some(_) => Kept::Earlier,
        })
    }

    /// Keeps the list of the account with the number `owner`. After a crash
    /// or a power cut at any moment, the file holds the old list or the new
    /// one.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account or home folder, and when the list
    /// cannot be written. The old one is then still there, unless only the
    /// last step failed: the new one may then be lost in a power cut.
    pub fn write(&self, owner: u32, list: &List) -> io::Result<()> {
        let (seconds, parts) = self.accounts.home(owner)?;
        let new = self.file(owner, "new");
        let mut options = File::options();
        options.write(true).create(true).truncate(true).mode(0o600);
        let mut file = options.open(&new)?;
        let mark = [&seconds.to_be_bytes()[..], &parts.to_be_bytes()].concat();
        file.write_all(&[mark, list.write()].concat())?;
        file.sync_all()?;
        fs::rename(&new, self.file(owner, "list"))?;
        self.changed()
    }

    /// Removes one passkey of the account with the number `owner`.
    ///
    /// # Errors
    ///
    /// As for [`Store::read`] and [`Store::write`].
    pub fn remove(&self, owner: u32, id: &[u8; 32]) -> io::Result<()> {
        let Kept::Own(mut list) = self.read(owner)? else {
            return Err(ErrorKind::NotFound.into());
        };
        list.remove(id);
        self.write(owner, &list)
    }

    /// Gives the passkeys of an earlier account to the one that has its
    /// number now.
    ///
    /// # Errors
    ///
    /// As for [`Store::read`] and [`Store::write`].
    pub fn adopt(&self, owner: u32) -> io::Result<()> {
        let (_, list) = self.load(owner)?.ok_or(ErrorKind::NotFound)?;
        self.write(owner, &list)
    }

    /// Erases what is kept for this number, and says whether there was
    /// anything.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be removed.
    pub fn erase(&self, owner: u32) -> io::Result<bool> {
        let new = removed(self.file(owner, "new"))?;
        let list = removed(self.file(owner, "list"))?;
        self.changed().map(|()| new || list)
    }

    /// Erases the lists of accounts that are gone.
    ///
    /// # Errors
    ///
    /// Fails, and erases nothing, when it is not known who has an account.
    pub fn tidy(&self) -> io::Result<()> {
        let accounts = self.accounts.all();
        let entries: io::Result<Vec<_>> = fs::read_dir(&self.folder).and_then(Iterator::collect);
        for entry in entries? {
            let name = entry.file_name();
            let number = name.to_str().and_then(|name| name.split_once('.'));
            let Some(Ok(owner)) = number.map(|(number, _)| number.parse()) else {
                continue;
            };
            let among = |all: &Vec<(u32, PathBuf)>| all.iter().any(|(number, _)| *number == owner);
            let named = accounts.as_ref().is_ok_and(among);
            if gone(accounts.is_ok(), named) {
                self.erase(owner)?;
            }
        }
        accounts.map(drop)
    }

    /// The list in the file, and when the home folder of its account was made.
    fn load(&self, owner: u32) -> io::Result<Option<(Made, List)>> {
        let bytes = match fs::read(self.file(owner, "list")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let kept = marked(&bytes).ok_or(ErrorKind::InvalidData)?;
        Ok(Some(kept))
    }

    fn changed(&self) -> io::Result<()> {
        self.changes.fetch_add(1, Ordering::Release);
        self.open.sync_all()
    }

    /// The name comes from the number alone, so one person never gets the
    /// list of another.
    fn file(&self, owner: u32, kind: &str) -> PathBuf {
        self.folder.join(format!("{owner}.{kind}"))
    }
}

fn marked(bytes: &[u8]) -> Option<(Made, List)> {
    let (seconds, rest) = bytes.split_first_chunk()?;
    let (parts, list) = rest.split_first_chunk()?;
    let made = (u64::from_be_bytes(*seconds), u32::from_be_bytes(*parts));
    Some((made, List::read(list)?))
}

fn removed(file: PathBuf) -> io::Result<bool> {
    match fs::remove_file(file) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}
