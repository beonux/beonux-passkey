// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Notices that another person may have come to the screen.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

/// The seat of logind. It puts a new file there with every change of the
/// person in front of the screen. What is in the file is not read.
#[derive(Debug)]
pub struct Seat {
    path: PathBuf,
    seen: (u64, i64, i64),
}

impl Seat {
    /// The seat kept in this file, as it is now.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file.
    pub fn at(path: PathBuf) -> io::Result<Self> {
        let seen = (0, 0, 0);
        let mut seat = Self { path, seen };
        seat.changed()?;
        Ok(seat)
    }

    /// Whether anything changed since the last call.
    ///
    /// # Errors
    ///
    /// Fails when the file is gone.
    pub fn changed(&mut self) -> io::Result<bool> {
        let file = self.path.metadata()?;
        let now = (file.ino(), file.mtime(), file.mtime_nsec());
        Ok(std::mem::replace(&mut self.seen, now) != now)
    }
}
