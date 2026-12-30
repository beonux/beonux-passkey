// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The form of messages: every right one comes back the same, and every
//! other way to write it is refused.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_passkey::cbor::{Malformed, Value};
use Value::{Bool, Bytes, List, Map, Number, Other, Text};

#[test]
fn values_are_read_and_written_the_same() {
    // The examples of RFC 8949, appendix A, as far as CTAP allows them.
    let cases: [(&[u8], Value<'_>); 25] = [
        (&[0x00], Number(0)),
        (&[0x17], Number(23)),
        (&[0x18, 0x18], Number(24)),
        (&[0x18, 0xFF], Number(255)),
        (&[0x19, 0x01, 0x00], Number(256)),
        (&[0x19, 0x03, 0xE8], Number(1000)),
        (&[0x1A, 0x00, 0x01, 0x00, 0x00], Number(65_536)),
        (&[0x1A, 0x00, 0x0F, 0x42, 0x40], Number(1_000_000)),
        (&[0x1B, 0, 0, 0, 1, 0, 0, 0, 0], Number(4_294_967_296)),
        (
            &[0x1B, 0x7F, 255, 255, 255, 255, 255, 255, 255],
            Number(i64::MAX),
        ),
        (&[0x20], Number(-1)),
        (&[0x26], Number(-7)),
        (&[0x38, 0x63], Number(-100)),
        (
            &[0x3B, 0x7F, 255, 255, 255, 255, 255, 255, 255],
            Number(i64::MIN),
        ),
        (&[0x40], Bytes(&[])),
        (&[0x44, 1, 2, 3, 4], Bytes(&[1, 2, 3, 4])),
        (&[0x60], Text("")),
        (&[0x62, 0xC3, 0xBC], Text("ü")),
        (&[0x80], List(vec![])),
        (
            &[0x83, 1, 2, 3],
            List(vec![Number(1), Number(2), Number(3)]),
        ),
        (&[0xA0], Map(vec![])),
        (&[0xF4], Bool(false)),
        (&[0xF5], Bool(true)),
        (&[0xF6], Other(&[0xF6])),
        (&[0xF9, 0x3E, 0x00], Other(&[0xF9, 0x3E, 0x00])),
    ];
    for (bytes, value) in cases {
        assert_eq!(Value::read(bytes).as_ref(), Ok(&value));
        assert_eq!(value.write(), bytes);
    }
    for number in [&[0xFA, 1, 2, 3, 4][..], &[0xFB, 1, 2, 3, 4, 5, 6, 7, 8]] {
        assert_eq!(Value::read(number).expect("a fraction").write(), number);
    }
}

#[test]
fn another_way_to_write_a_value_is_refused() {
    let cases: [&[u8]; 28] = [
        &[],
        &[0, 0],
        // Longer than needed.
        &[0x18, 23],
        &[0x19, 0, 255],
        &[0x1A, 0, 0, 255, 255],
        &[0x1B, 0, 0, 0, 0, 255, 255, 255, 255],
        &[0x58, 1, 7],
        // Of a length that is not told, or that does not exist.
        &[0x1C],
        &[0x5F, 0x41, 1, 0xFF],
        &[0x9F, 1, 0xFF],
        // More than fits.
        &[0x1B, 0x80, 0, 0, 0, 0, 0, 0, 0],
        &[0x3B, 0x80, 0, 0, 0, 0, 0, 0, 0],
        // Cut.
        &[0x18],
        &[0x42, 1],
        &[0x62, 0x61],
        &[0x82, 1],
        &[0x9B, 255, 255, 255, 255, 255, 255, 255, 255],
        &[0xA1],
        &[0xA1, 1],
        &[0xF9, 0],
        // Not a text.
        &[0x61, 0xFF],
        // A tag.
        &[0xC1, 0],
        // Values without a meaning.
        &[0xF7],
        &[0xF8, 32],
        // Keys twice, and in the wrong order.
        &[0xA2, 1, 0, 1, 0],
        &[0xA2, 2, 0, 1, 0],
        &[0xA2, 0x62, 0x61, 0x61, 0, 0x61, 0x62, 0],
        &[0xA2, 0x20, 0, 1, 0],
    ];
    for bytes in cases {
        assert_eq!(Value::read(bytes), Err(Malformed), "{bytes:x?}");
    }
}

#[test]
fn four_levels_are_the_most() {
    assert!(Value::read(&[0x81, 0x81, 0x81, 0x81, 1]).is_ok());
    assert!(Value::read(&[0x81, 0x81, 0x81, 0x81, 0x80]).is_err());
    assert!(Value::read(&[0x81, 0x81, 0x81, 0x81, 0xA0]).is_err());
    assert!(Value::read(&[0x81; 9000]).is_err());
}

#[test]
fn a_map_is_put_in_order_and_answers_by_name() {
    let map = Value::map(vec![
        (Text("aa"), Number(4)),
        (Text("b"), Number(3)),
        (Number(-1), Number(2)),
        (Number(10), Number(1)),
    ]);
    let written = [0xA4, 10, 1, 0x20, 2, 0x61, b'b', 3, 0x62, b'a', b'a', 4];
    assert_eq!(map.write(), written);
    assert_eq!(Value::read(&written).as_ref(), Ok(&map));
    assert_eq!(map.get(&Text("b")), Some(&Number(3)));
    assert_eq!(map.get(&Text("c")), None);
    assert_eq!(Number(1).get(&Text("b")), None);
}
