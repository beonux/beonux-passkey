// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A TPM in software, for the tests and the benchmarks: `swtpm`.

use beonux_passkey::tpm::Tpm;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;
use std::{env, fs, process, thread};

/// Runs until it is dropped, with its state in a folder of its own.
pub struct Swtpm {
    program: Child,
    folder: PathBuf,
}

impl Swtpm {
    pub fn start(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("beonux-passkey-{}-{name}", process::id()));
        fs::create_dir_all(&folder).expect("a folder for the state");
        let path = |file: &str| folder.join(file).display().to_string();
        let program = Command::new("swtpm")
            .args(["socket", "--tpm2", "--flags", "not-need-init,startup-clear"])
            .args(["--tpmstate", &format!("dir={}", folder.display())])
            .args(["--server", &format!("type=unixio,path={}", path("tpm"))])
            .args(["--ctrl", &format!("type=unixio,path={}", path("control"))])
            .spawn()
            .expect("these tests need the program swtpm");
        Self { program, folder }
    }

    pub fn connect(&self) -> Tpm<UnixStream> {
        for _ in 0..200 {
            if let Ok(socket) = UnixStream::connect(self.folder.join("tpm")) {
                return Tpm::new(socket);
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("swtpm does not answer");
    }
}

impl Drop for Swtpm {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}
