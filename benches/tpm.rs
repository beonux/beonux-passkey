// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How long each step takes with `swtpm`, a TPM in software. A real chip is
//! much slower; `make bench` shows what this program adds.

#[path = "../tests/common/mod.rs"]
mod common;

use common::Swtpm;
use std::hint::black_box;
use std::time::Instant;

fn time<T>(name: &str, mut step: impl FnMut() -> T) {
    let mut rounds: Vec<_> = (0..99)
        .map(|_| {
            let start = Instant::now();
            black_box(step());
            start.elapsed()
        })
        .collect();
    rounds.sort_unstable();
    println!("{name:<34} {:>10.1} µs", rounds[49].as_secs_f64() * 1e6);
}

fn main() {
    let swtpm = Swtpm::start("bench");
    let mut tpm = swtpm.connect();
    let key = tpm.make().expect("a key");
    let signature = tpm.sign(&key, &[1; 32]).expect("a signature");
    println!("the middle of 99 rounds");
    time("make a key", || tpm.make());
    time("sign", || tpm.sign(&key, &[1; 32]));
    time("hash 200 bytes", || tpm.hash(&[1; 200]));
    time("read the point of a key", || key.point());
    time("write a signature in DER", || signature.der());
}
