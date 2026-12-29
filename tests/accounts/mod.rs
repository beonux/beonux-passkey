// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A list of accounts like `/etc/passwd`, with a home folder for each.

use std::fs;
use std::path::{Path, PathBuf};

/// Writes `folder/passwd` with root and these accounts, and makes the homes
/// that are not there yet.
pub fn accounts(folder: &Path, owners: &[u32]) -> PathBuf {
    let mut text = "root:x:0:0::/root:/bin/sh\n".to_owned();
    for owner in owners {
        let home = home(folder, *owner);
        fs::create_dir_all(&home).expect("a home");
        let home = home.display();
        text += &format!("person{owner}:x:{owner}:{owner}:A person:{home}:/bin/sh\n");
    }
    let file = folder.join("passwd");
    fs::write(&file, text).expect("the accounts");
    file
}

/// The home folder of an account.
pub fn home(folder: &Path, owner: u32) -> PathBuf {
    folder.join(format!("home-{owner}"))
}
