// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where the lists are kept: one file for each person, in a folder that only
//! the service can open.

use super::List;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

/// The folder with the lists.
#[derive(Debug)]
pub struct Store {
    folder: PathBuf,
    open: File,
}

impl Store {
    /// Uses `folder`, which must be there and belong to the service alone.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be opened.
    pub fn open(folder: PathBuf) -> io::Result<Self> {
        let open = File::open(&folder)?;
        Ok(Self { folder, open })
    }

    /// The list of the person with the number `owner`; empty when there is
    /// none yet.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or is damaged. It is never taken
    /// for an empty list, for the next passkey would then erase the others.
    pub fn read(&self, owner: u32) -> io::Result<List> {
        match fs::read(self.file(owner, "list")) {
            Ok(bytes) => List::read(&bytes).ok_or_else(|| ErrorKind::InvalidData.into()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(List::default()),
            Err(error) => Err(error),
        }
    }

    /// Keeps the list of the person with the number `owner`. After a crash or
    /// a power cut at any moment, the file holds the old list or the new one.
    ///
    /// # Errors
    ///
    /// Fails when the list cannot be written. The old one is then still there,
    /// unless only the last step failed: the new one may then be lost in a
    /// power cut.
    pub fn write(&self, owner: u32, list: &List) -> io::Result<()> {
        let new = self.file(owner, "new");
        let mut options = File::options();
        options.write(true).create(true).truncate(true).mode(0o600);
        let mut file = options.open(&new)?;
        file.write_all(&list.write())?;
        file.sync_all()?;
        fs::rename(&new, self.file(owner, "list"))?;
        self.open.sync_all()
    }

    /// The name comes from the number alone, so one person never gets the
    /// list of another.
    fn file(&self, owner: u32, kind: &str) -> PathBuf {
        self.folder.join(format!("{owner}.{kind}"))
    }
}
