// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The service that keeps passkeys on this computer:
//! `beonux-passkeyd UHID TPM SEAT PASSWD SOCKET FOLDER`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_passkey::list::{Accounts, Store};
use beonux_passkey::person::Bus;
use beonux_passkey::service::{run, Around, Service};
use beonux_passkey::tpm::Tpm;
use beonux_passkey::watch::Watch;
use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

fn main() -> io::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    // No paths by themselves: nothing opens a real TPM by accident.
    let given = <[String; 6]>::try_from(given);
    let [uhid, tpm, seat, passwd, socket, folder] =
        given.map_err(|_| io::Error::other("needs UHID TPM SEAT PASSWD SOCKET FOLDER"))?;
    let tpm = Tpm::new(device(&tpm)?);
    let accounts = Accounts::at(passwd.clone().into());
    let store = Arc::new(Store::open(folder.into(), accounts)?);
    let linux = Arc::new(device(&uhid)?);
    let hears = Arc::clone(&linux);
    let service = Service::new(tpm, store, Bus::default(), Instant::now());
    let hear = Box::new(move |space: &mut [u8]| (&*hears).read(space));
    let page = listen(&socket)?;
    let around = Around {
        hear,
        page,
        seat: Watch::new(seat.into()),
        accounts: Watch::new(passwd.into()),
    };
    run(service, around, &mut |message| (&*linux).write_all(message))
}

/// Everyone may ask; each person hears about their own passkeys only.
fn listen(socket: &str) -> io::Result<UnixListener> {
    let page = UnixListener::bind(socket);
    let open = Permissions::from_mode(0o666);
    page.and_then(|page| fs::set_permissions(socket, open).map(|()| page))
}

fn device(path: impl AsRef<Path>) -> io::Result<File> {
    File::options().read(true).write(true).open(path)
}
