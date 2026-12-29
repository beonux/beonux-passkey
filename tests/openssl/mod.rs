// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What OpenSSL says about our hashes and signatures.

use std::io::Write;
use std::process::{Command, Stdio};
use std::{env, fs, process};

/// What comes before the two coordinates in a public key file on P-256.
const PUBLIC_KEY: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 6, 7, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1, 6, 8, 0x2A, 0x86, 0x48, 0xCE,
    0x3D, 3, 1, 7, 3, 0x42, 0, 4,
];

pub fn openssl(words: &[&str], input: &[u8]) -> Vec<u8> {
    let mut program = Command::new("openssl")
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("these tests need the program openssl");
    let mut stdin = program.stdin.take().expect("an open input");
    stdin.write_all(input).expect("openssl reads its input");
    drop(stdin);
    program.wait_with_output().expect("openssl ends").stdout
}

/// The two coordinates of a public key.
pub type Point = ([u8; 32], [u8; 32]);

/// Whether OpenSSL accepts the signature of `text`.
pub fn accepted(name: &str, point: &Point, signature: &[u8], text: &[u8]) -> bool {
    let file = |what: &str| {
        let name = format!("beonux-passkey-{}-{name}.{what}", process::id());
        env::temp_dir().join(name).display().to_string()
    };
    let (x, y) = point;
    fs::write(file("key"), [&PUBLIC_KEY[..], x, y].concat()).expect("a file");
    fs::write(file("sig"), signature).expect("a file");
    let (key, signature) = (file("key"), file("sig"));
    let words = ["dgst", "-sha256", "-keyform", "DER", "-verify", &key];
    let said = openssl(&[&words[..], &["-signature", &signature]].concat(), text);
    fs::remove_file(key).expect("the file is there");
    fs::remove_file(signature).expect("the file is there");
    said == b"Verified OK\n"
}
