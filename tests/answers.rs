// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Answers that no working TPM gives: cut, too long, of another kind.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_passkey::tpm::wire::{sized, Reader};
use beonux_passkey::tpm::{Error, Key, Signature, Tpm, MOST_TO_HASH};
use std::collections::VecDeque;
use std::io::{self, Read, Write};

/// Gives the prepared answers, one for each command, and then fails. Without
/// any answer from the start, it does not even take a command.
struct Fake(VecDeque<Vec<u8>>, bool);

impl Write for Fake {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.1 {
            return Err(io::Error::other("closed"));
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Fake {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let answer = self.0.pop_front();
        let answer = answer.ok_or_else(|| io::Error::other("no answer is left"))?;
        into[..answer.len()].copy_from_slice(&answer);
        Ok(answer.len())
    }
}

fn answer(code: u32, body: &[u8]) -> Vec<u8> {
    let count = u32::try_from(10 + body.len()).expect("a short answer");
    [
        &[0x80, 1][..],
        &count.to_be_bytes(),
        &code.to_be_bytes(),
        body,
    ]
    .concat()
}

fn yes(body: &[u8]) -> Vec<u8> {
    answer(0, body)
}

/// Parameters with their length before them.
fn counted(parameters: &[u8]) -> Vec<u8> {
    let count = u32::try_from(parameters.len()).expect("a short answer");
    yes(&[&count.to_be_bytes(), parameters].concat())
}

fn tpm(answers: &[Vec<u8>]) -> Tpm {
    Tpm::new(Fake(answers.iter().cloned().collect(), answers.is_empty()))
}

const HANDLE: [u8; 4] = [0x80, 0, 0, 1];
const KIND: [u8; 20] = [
    0, 0x23, 0, 0x0B, 0, 4, 4, 0x72, 0, 0, 0, 0x10, 0, 0x18, 0, 0x0B, 0, 3, 0, 0x10,
];

fn public(x: &[u8], y: &[u8]) -> Vec<u8> {
    let point = [sized(x).expect("short"), sized(y).expect("short")].concat();
    [&KIND[..], &point].concat()
}

fn key(public: Vec<u8>) -> Key {
    let private = vec![1; 8];
    Key { private, public }
}

/// How `sign` ends when the TPM answers with `signed` to the last question.
fn signing(signed: &[u8]) -> Result<Signature, Error> {
    let loaded = yes(&HANDLE);
    let answers = [loaded.clone(), loaded, counted(signed), yes(&[]), yes(&[])];
    tpm(&answers).sign(&key(public(&[1], &[2])), &[0; 32])
}

/// How `make` ends when the TPM answers with `made`.
fn making(made: &[u8]) -> Result<Key, Error> {
    tpm(&[yes(&HANDLE), counted(made), yes(&[])]).make()
}

#[test]
fn zeros_in_front_come_back() {
    let (x, y) = key(public(&[5], &[6; 32])).point().expect("a point");
    assert_eq!((x[30], x[31], y), (0, 5, [6; 32]));
    let long = key(public(&[5; 33], &[6]));
    assert!(matches!(long.point(), Err(Error::Unexpected)));
}

#[test]
fn a_public_part_of_another_kind_is_no_point() {
    let mut other = public(&[1], &[2]);
    other[1] = 1;
    assert!(matches!(key(other).point(), Err(Error::Unexpected)));
    let mut more = public(&[1], &[2]);
    more.push(0);
    assert!(matches!(key(more).point(), Err(Error::Unexpected)));
    let whole = public(&[1], &[2]);
    for length in 0..whole.len() {
        let cut = key(whole[..length].to_vec());
        assert!(matches!(cut.point(), Err(Error::Short)), "{length}");
    }
}

#[test]
fn a_cut_answer_makes_no_key() {
    let parts = [sized(&[1; 8]), sized(&public(&[1], &[2]))];
    let made = parts.map(|part| part.expect("short")).concat();
    assert_eq!(making(&made).expect("a key").private, [1; 8]);
    for length in 0..made.len() {
        assert!(matches!(making(&made[..length]), Err(Error::Short)));
    }
    let other = [sized(&[1; 8]), sized(&[0; 28])].map(|part| part.expect("short"));
    assert!(matches!(making(&other.concat()), Err(Error::Unexpected)));
    let empty = tpm(&[yes(&HANDLE), yes(&[0, 0]), yes(&[])]).make();
    assert!(matches!(empty, Err(Error::Short)));
    let less = tpm(&[yes(&HANDLE), yes(&[0, 0, 0, 9, 1]), yes(&[])]).make();
    assert!(matches!(less, Err(Error::Short)));
}

#[test]
fn a_cut_or_strange_answer_is_no_signature() {
    let signed = [&[0, 0x18, 0, 0x0B][..], &[0, 1, 9], &[0, 1, 8]].concat();
    let right = signing(&signed).expect("a signature");
    assert_eq!((right.r[31], right.s[31]), (9, 8));
    for length in 0..signed.len() {
        assert!(matches!(signing(&signed[..length]), Err(Error::Short)));
    }
    let other = [&[0, 0x14, 0, 0x0B][..], &signed[4..]].concat();
    assert!(matches!(signing(&other), Err(Error::Unexpected)));
    let more = [&signed[..], &[0]].concat();
    assert!(matches!(signing(&more), Err(Error::Unexpected)));
    let short = tpm(&[yes(&HANDLE), yes(&HANDLE), yes(&[]), yes(&[]), yes(&[])]);
    let short = { short }.sign(&key(public(&[1], &[2])), &[0; 32]);
    assert!(matches!(short, Err(Error::Short)));
}

#[test]
fn a_device_that_stops_is_told_at_each_step() {
    let whole = [
        yes(&HANDLE),
        yes(&HANDLE),
        counted(&[0, 0x18, 0, 0x0B, 0, 1, 9, 0, 1, 8]),
        yes(&[]),
        yes(&[]),
    ];
    for count in 0..whole.len() {
        let stopped = tpm(&whole[..count]).sign(&key(public(&[1], &[2])), &[0; 32]);
        assert!(matches!(stopped, Err(Error::Device(_))), "{count}");
    }
    assert!(matches!(tpm(&[]).hash(b"text"), Err(Error::Device(_))));
    let parts = [sized(&[1; 8]), sized(&public(&[1], &[2]))];
    let parts = parts.map(|part| part.expect("short")).concat();
    let not_forgotten = tpm(&[yes(&HANDLE), counted(&parts)]).make();
    assert!(matches!(not_forgotten, Err(Error::Device(_))));
    assert!(matches!(tpm(&[]).make(), Err(Error::Device(_))));
    let made = tpm(&[yes(&HANDLE)]).make();
    assert!(matches!(made, Err(Error::Device(_))));
    let no_handle = tpm(&[yes(&HANDLE), yes(&[1]), yes(&[])]);
    let no_handle = { no_handle }.sign(&key(public(&[1], &[2])), &[0; 32]);
    assert!(matches!(no_handle, Err(Error::Short)));
    assert!(matches!(tpm(&[yes(&[1])]).make(), Err(Error::Short)));
}

#[test]
fn a_header_must_be_right() {
    let cases = [vec![], vec![0x80, 1, 0], vec![0x80, 1, 0, 0, 0, 10, 0]];
    for cut in cases {
        assert!(matches!(tpm(&[cut]).hash(b"text"), Err(Error::Short)));
    }
    let mut wrong = yes(&[0; 4]);
    wrong[5] = 99;
    assert!(matches!(
        tpm(&[wrong]).hash(b"text"),
        Err(Error::Unexpected)
    ));
    let refused = tpm(&[answer(0x101, &[])]).hash(b"text");
    assert!(matches!(refused, Err(Error::Refused(0x101))));
}

#[test]
fn a_hash_has_32_bytes() {
    let short = tpm(&[yes(&[0, 2, 1, 1])]).hash(b"text");
    assert!(matches!(short, Err(Error::Unexpected)));
    assert!(matches!(tpm(&[yes(&[0])]).hash(b"text"), Err(Error::Short)));
}

#[test]
fn what_is_too_long_is_not_sent() {
    for length in [MOST_TO_HASH + 1, 65_536] {
        let long = tpm(&[]).hash(&vec![0; length]);
        assert!(matches!(long, Err(Error::Long)));
    }
    let answers = [yes(&HANDLE), yes(&[])];
    let sign = |private, public| {
        let key = Key { private, public };
        tpm(&answers).sign(&key, &[0; 32])
    };
    let (longest, longer) = (vec![0; 65_535], vec![0; 65_536]);
    let ends = [
        sign(longest.clone(), longest.clone()),
        sign(longer.clone(), vec![]),
        sign(vec![], longer),
    ];
    for end in ends {
        assert!(matches!(end, Err(Error::Long)));
    }
}

#[test]
fn a_reader_takes_nothing_when_too_little_is_left() {
    let mut reader = Reader::new(&[0, 1, 2]);
    assert!(matches!(reader.long(), Err(Error::Short)));
    assert!(matches!(reader.end(), Err(Error::Unexpected)));
    assert_eq!(reader.short().expect("two bytes"), 1);
    assert_eq!(reader.take(1).expect("one byte"), [2]);
    assert!(reader.end().is_ok());
    assert_eq!(
        Reader::new(&[1, 2, 3, 4]).long().expect("four"),
        0x0102_0304
    );
}

#[test]
fn der_keeps_numbers_above_zero_and_short() {
    let mut r = [0; 32];
    r[31] = 0x80;
    let small = Signature { r, s: [0; 32] };
    assert_eq!(small.der(), [0x30, 7, 2, 2, 0, 0x80, 2, 1, 0]);
    let (r, s) = ([0xFF; 32], [0x7F; 32]);
    let large = Signature { r, s }.der();
    assert_eq!((large.len(), large[1]), (71, 69));
    assert_eq!(large[2..6], [2, 33, 0, 0xFF]);
    assert_eq!(large[37..40], [2, 32, 0x7F]);
}

#[test]
fn each_error_says_what_happened() {
    let told = [
        (
            Error::Device(io::Error::other("gone")),
            "The TPM cannot be reached: gone",
        ),
        (Error::Refused(0x922), "The TPM refused with 0x922."),
        (Error::Short, "The answer of the TPM ends too early."),
        (Error::Long, "This is too long for the TPM."),
        (
            Error::Unexpected,
            "The answer of the TPM is not what was asked.",
        ),
    ];
    for (error, text) in told {
        assert_eq!(error.to_string(), text);
    }
}
