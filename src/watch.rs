// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Notices that a file was replaced.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

/// A file that is looked at by its name, now and again. Two matter here: the
/// seat of logind, which is a new file with every change of the person in
/// front of the screen, and the list of accounts.
#[derive(Debug)]
pub struct Watch {
    path: PathBuf,
    seen: (u64, i64, i64),
}

impl Watch {
    /// Nothing is looked at yet, so the first look finds a change.
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        let seen = (0, 0, 0);
        Self { path, seen }
    }

    /// Whether anything changed since the last call.
    ///
    /// # Errors
    ///
    /// Fails when the file is not there.
    pub fn changed(&mut self) -> io::Result<bool> {
        let file = self.path.metadata()?;
        let now = (file.ino(), file.mtime(), file.mtime_nsec());
        Ok(std::mem::replace(&mut self.seen, now) != now)
    }
}
