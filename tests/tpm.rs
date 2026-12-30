// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The language of the TPM, spoken with `swtpm`. OpenSSL says whether the
//! hashes and signatures are right.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod common;
mod openssl;

use beonux_passkey::tpm::{Error, Tpm, MOST_TO_HASH};
use common::Swtpm;
use openssl::{accepted, openssl};

#[test]
fn a_new_key_signs() {
    let swtpm = Swtpm::start("signs");
    let mut tpm = Tpm::new(swtpm.socket());
    let key = tpm.make().expect("a key");
    let point = key.point().expect("a point");
    // Often enough that numbers with a zero or a high bit in front come up.
    for round in 0..40_u8 {
        let text = [round; 100];
        let digest = tpm.hash(&text).expect("a hash");
        let signature = tpm.sign(&key, &digest).expect("a signature").der();
        assert!(accepted("signs", &point, &signature, &text));
        assert!(!accepted("signs", &point, &signature, b"another text"));
    }
}

#[test]
fn each_key_is_another_one() {
    let swtpm = Swtpm::start("another");
    let mut tpm = Tpm::new(swtpm.socket());
    let first = tpm.make().expect("a key");
    let point = first.point().expect("a point");
    let second = tpm.make().expect("a key").point().expect("a point");
    assert_ne!(point, second);
    let digest = tpm.hash(b"text").expect("a hash");
    let signature = tpm.sign(&first, &digest).expect("a signature").der();
    assert!(accepted("another", &point, &signature, b"text"));
    assert!(!accepted("another", &second, &signature, b"text"));
}

#[test]
fn a_key_of_another_tpm_is_refused() {
    let (here, there) = (Swtpm::start("here"), Swtpm::start("there"));
    let key = Tpm::new(here.socket()).make().expect("a key");
    let answer = Tpm::new(there.socket()).sign(&key, &[1; 32]);
    assert!(matches!(answer, Err(Error::Refused(_))), "{answer:?}");
}

#[test]
fn a_changed_key_is_refused_and_leaves_nothing_behind() {
    let swtpm = Swtpm::start("changed");
    let mut tpm = Tpm::new(swtpm.socket());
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
    let mut tpm = Tpm::new(swtpm.socket());
    for length in [0, 1, 200, MOST_TO_HASH] {
        let text = vec![7; length];
        let expected = openssl(&["dgst", "-sha256", "-binary"], &text);
        assert_eq!(tpm.hash(&text).expect("a hash").to_vec(), expected);
    }
}
