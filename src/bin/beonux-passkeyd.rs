// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The service that keeps passkeys on this computer:
//! `beonux-passkeyd UHID TPM SEAT FOLDER`.

use beonux_passkey::list::Store;
use beonux_passkey::person::{Bus, Seat};
use beonux_passkey::service::{run, Service};
use beonux_passkey::tpm::Tpm;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

fn main() -> io::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    // No paths by themselves: nothing opens a real TPM by accident.
    let given = <[String; 4]>::try_from(given);
    let [uhid, tpm, seat, folder] =
        given.map_err(|_| io::Error::other("needs UHID TPM SEAT FOLDER"))?;
    let tpm = Tpm::new(device(&tpm)?);
    let seat = Seat::at(seat.into())?;
    let store = Store::open(folder.into())?;
    let linux = Arc::new(device(&uhid)?);
    let hears = Arc::clone(&linux);
    let service = Service::new(tpm, store, Bus::default(), Instant::now());
    let hear = Box::new(move |space: &mut [u8]| (&*hears).read(space));
    run(service, seat, hear, &mut |message| {
        (&*linux).write_all(message)
    })
}

fn device(path: impl AsRef<Path>) -> io::Result<File> {
    File::options().read(true).write(true).open(path)
}
