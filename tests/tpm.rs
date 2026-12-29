// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The language of the TPM, spoken with `swtpm`. OpenSSL says whether the
//! hashes and signatures are right.

mod common;

use beonux_passkey::tpm::{Error, Key, Signature, MOST_TO_HASH};
use common::Swtpm;
use std::io::Write;
use std::process::{Command, Stdio};
use std::{env, fs, process};

/// What comes before the two coordinates in a public key file on P-256.
const PUBLIC_KEY: [u8; 27] = [
    0x30, 0x59, 0x30, 0x13, 6, 7, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1, 6, 8, 0x2A, 0x86, 0x48, 0xCE,
    0x3D, 3, 1, 7, 3, 0x42, 0, 4,
];

fn openssl(words: &[&str], input: &[u8]) -> Vec<u8> {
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

/// Whether OpenSSL accepts the signature of `text`.
fn accepted(name: &str, key: &Key, signature: Signature, text: &[u8]) -> bool {
    let file = |what: &str| {
        let name = format!("beonux-passkey-{}-{name}.{what}", process::id());
        env::temp_dir().join(name).display().to_string()
    };
    let (x, y) = key.point().expect("a point");
    fs::write(file("key"), [&PUBLIC_KEY[..], &x, &y].concat()).expect("a file");
    fs::write(file("sig"), signature.der()).expect("a file");
    let (key, signature) = (file("key"), file("sig"));
    let words = ["dgst", "-sha256", "-keyform", "DER", "-verify", &key];
    let said = openssl(&[&words[..], &["-signature", &signature]].concat(), text);
    fs::remove_file(key).expect("the file is there");
    fs::remove_file(signature).expect("the file is there");
    said == b"Verified OK\n"
}

#[test]
fn a_new_key_signs() {
    let swtpm = Swtpm::start("signs");
    let mut tpm = swtpm.connect();
    let key = tpm.make().expect("a key");
    // Often enough that numbers with a zero or a high bit in front come up.
    for round in 0..40_u8 {
        let text = [round; 100];
        let digest = tpm.hash(&text).expect("a hash");
        let signature = tpm.sign(&key, &digest).expect("a signature");
        assert!(accepted("signs", &key, signature, &text));
        assert!(!accepted("signs", &key, signature, b"another text"));
    }
}

#[test]
fn each_key_is_another_one() {
    let swtpm = Swtpm::start("another");
    let mut tpm = swtpm.connect();
    let (first, second) = (tpm.make().expect("a key"), tpm.make().expect("a key"));
    assert_ne!(
        first.point().expect("a point"),
        second.point().expect("a point")
    );
    let digest = tpm.hash(b"text").expect("a hash");
    let signature = tpm.sign(&first, &digest).expect("a signature");
    assert!(accepted("another", &first, signature, b"text"));
    assert!(!accepted("another", &second, signature, b"text"));
}

#[test]
fn a_key_of_another_tpm_is_refused() {
    let (here, there) = (Swtpm::start("here"), Swtpm::start("there"));
    let key = here.connect().make().expect("a key");
    let answer = there.connect().sign(&key, &[1; 32]);
    assert!(matches!(answer, Err(Error::Refused(_))), "{answer:?}");
}

#[test]
fn a_changed_key_is_refused_and_leaves_nothing_behind() {
    let swtpm = Swtpm::start("changed");
    let mut tpm = swtpm.connect();
    let key = tpm.make().expect("a key");
    let mut changed = key.clone();
    changed.private[40] ^= 1;
    // A TPM holds a few keys at a time: this fails soon if one stays.
    for _ in 0..20 {
        let answer = tpm.sign(&changed, &[1; 32]);
        assert!(matches!(answer, Err(Error::Refused(_))), "{answer:?}");
    }
    assert!(tpm.sign(&key, &[1; 32]).is_ok());
}

#[test]
fn hashes_are_those_of_openssl() {
    let swtpm = Swtpm::start("hashes");
    let mut tpm = swtpm.connect();
    for length in [0, 1, 200, MOST_TO_HASH] {
        let text = vec![7; length];
        let expected = openssl(&["dgst", "-sha256", "-binary"], &text);
        assert_eq!(tpm.hash(&text).expect("a hash").to_vec(), expected);
    }
}
