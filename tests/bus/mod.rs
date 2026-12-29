// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A stand-in for `busctl`: a script that gives the answers of a test.

use beonux_passkey::person::Bus;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use std::{env, fs, process, thread};

pub const SEAT: &str = r#"(so) "7" "/org/freedesktop/login1/session/_37""#;
const PERSON: &str = "(uo) 1000 \"/org/freedesktop/login1/user/_1000\"\ns \"user\"\nb false";
pub const YES: &str = "(bba{ss}) true false 0";

/// A `busctl` that gives these answers, in a folder of its own.
pub struct Fake {
    pub folder: PathBuf,
    pub bus: Bus,
}

impl Fake {
    pub fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("beonux-passkey-{}-bus-{name}", process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let program = folder.join("busctl");
        let script =
            "#!/bin/sh\nPATH=/usr/bin:/bin\ncd \"${0%/*}\"\nprintf '%s\\n' \"$@\" > \"said-$3\"\n\
            case $* in *CheckAuth*) f=answer;; *.Seat*) f=seat;; *systemd1*) f=manager; [ -e last ] && rm busctl;; *) f=session;; esac\n\
            while [ $f = answer ] && [ -e wait ]; do sleep 0.01; done\n\
            [ -e $f ] && cat $f\n";
        fs::write(&program, script).expect("the script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("it can run");
        // Another test that starts a program right now may still hold the file.
        while Command::new(&program).output().is_err() {
            thread::sleep(Duration::from_millis(5));
        }
        let fake = Self {
            folder,
            bus: Bus::with(program),
        };
        fake.set("seat", SEAT);
        fake.set("session", PERSON);
        fake.set("manager", "u 1057");
        fake.set("answer", YES);
        fake
    }

    pub fn set(&self, name: &str, text: &str) {
        fs::write(self.folder.join(name), text).expect("an answer");
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
