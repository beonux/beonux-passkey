// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What browsers ask, right and wrong, and the answers.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::answer::{self, Account, NewKey, Person, AAGUID};
use beonux_passkey::ctap::{Refusal, Request, User};
use Value::{Bool, Bytes, List, Number, Text};

type Entries<'a> = Vec<(Value<'a>, Value<'a>)>;

fn named<'a>(entries: &[(&'a str, Value<'a>)]) -> Value<'a> {
    let entry = |(name, value): &(&'a str, Value<'a>)| (Text(name), value.clone());
    Value::map(entries.iter().map(entry).collect())
}

fn message(command: u8, entries: &[(i64, Value<'_>)]) -> Vec<u8> {
    let entry = |(number, value): &(i64, _)| (Number(*number), Value::clone(value));
    let map: Entries<'_> = entries.iter().map(entry).collect();
    [&[command][..], &Value::map(map).write()].concat()
}

fn kind(name: &str, number: i64) -> Value<'_> {
    named(&[("alg", Number(number)), ("type", Text(name))])
}

fn passkey<'a>(name: &'a str, id: &'a [u8]) -> Value<'a> {
    named(&[("id", Bytes(id)), ("type", Text(name))])
}

/// A right request for a new passkey.
fn make() -> Vec<(i64, Value<'static>)> {
    let site = named(&[("id", Text("example.org")), ("name", Text("Example"))]);
    let user = [
        ("id", Bytes(&[1, 2])),
        ("name", Text("anna@example.org")),
        ("displayName", Text("Anna")),
    ];
    let kinds = vec![kind("public-key", -257), kind("public-key", -7)];
    vec![
        (1, Bytes(&[7; 32])),
        (2, site),
        (3, named(&user)),
        (4, List(kinds)),
    ]
}

/// A right request to sign in.
fn sign_in() -> Vec<(i64, Value<'static>)> {
    vec![(1, Text("example.org")), (2, Bytes(&[7; 32]))]
}

/// `entries` with `value` at `number`, or without it.
fn with<'a>(
    mut entries: Vec<(i64, Value<'a>)>,
    number: i64,
    value: Option<Value<'a>>,
) -> Vec<(i64, Value<'a>)> {
    entries.retain(|(name, _)| *name != number);
    entries.extend(value.map(|value| (number, value)));
    entries
}

fn made(number: i64, value: Option<Value<'_>>) -> Result<Request, Refusal> {
    Request::read(&message(1, &with(make(), number, value)))
}

fn signed(number: i64, value: Option<Value<'_>>) -> Result<Request, Refusal> {
    Request::read(&message(2, &with(sign_in(), number, value)))
}

#[test]
fn a_new_passkey_is_asked_for() {
    let exclude = List(vec![passkey("public-key", &[5; 9]), passkey("other", &[6])]);
    let options = named(&[("rk", Bool(true)), ("uv", Bool(true)), ("new", Bool(true))]);
    let entries = with(with(make(), 5, Some(exclude)), 7, Some(options));
    let entries = with(entries, 6, Some(named(&[("credProtect", Number(2))])));
    let Ok(Request::Make(asked)) = Request::read(&message(1, &entries)) else {
        panic!("a right request");
    };
    assert_eq!(
        (asked.client_data, asked.website.as_str()),
        ([7; 32], "example.org")
    );
    assert_eq!(asked.user.id, [1, 2]);
    assert_eq!(asked.user.name.as_deref(), Some("anna@example.org"));
    assert_eq!(asked.user.display_name.as_deref(), Some("Anna"));
    assert_eq!(
        (asked.exclude, asked.discoverable),
        (vec![vec![5; 9]], true)
    );
}

#[test]
fn a_new_passkey_does_not_need_the_optional_parts() {
    let user = named(&[("id", Bytes(&[]))]);
    let Ok(Request::Make(asked)) = made(3, Some(user)) else {
        panic!("a right request");
    };
    let (id, name, display_name) = (vec![], None, None);
    let nobody = User {
        id,
        name,
        display_name,
    };
    assert_eq!(
        (asked.user, asked.exclude, asked.discoverable),
        (nobody, vec![], false)
    );
}

#[test]
fn long_names_are_shortened_between_two_letters() {
    for (name, length) in [
        ("a".repeat(65), 64),
        ("é".repeat(40), 64),
        ("€".repeat(30), 63),
    ] {
        let user = named(&[("id", Bytes(&[1])), ("name", Text(&name))]);
        let Ok(Request::Make(asked)) = made(3, Some(user)) else {
            panic!("a right request");
        };
        let short = asked.user.name.expect("a name");
        assert_eq!(short.len(), length);
        assert!(name.starts_with(&short));
    }
}

fn id(value: Value<'_>) -> Value<'_> {
    named(&[("id", value)])
}

fn only(value: Value<'_>) -> Value<'_> {
    List(vec![value])
}

fn refused(cases: &[(i64, Value<'_>, Refusal)]) {
    for (number, value, refusal) in cases {
        let answer = made(*number, Some(value.clone()));
        assert_eq!(answer, Err(*refusal), "{number} {value:?}");
    }
}

#[test]
fn a_new_passkey_needs_a_right_website_and_account() {
    use Refusal::{InvalidParameter, MissingParameter, UnexpectedType};
    for number in 1..=4 {
        assert_eq!(made(number, None), Err(MissingParameter));
        assert_eq!(made(number, Some(Number(1))), Err(UnexpectedType));
    }
    let account = |name| named(&[("id", Bytes(&[1])), (name, Number(1))]);
    refused(&[
        (1, Bytes(&[7; 31]), InvalidParameter),
        (2, named(&[]), MissingParameter),
        (2, id(Number(1)), UnexpectedType),
        (3, named(&[]), MissingParameter),
        (3, id(Text("1")), UnexpectedType),
        (3, id(Bytes(&[1; 65])), InvalidParameter),
        (3, account("name"), UnexpectedType),
        (3, account("displayName"), UnexpectedType),
    ]);
}

#[test]
fn a_new_passkey_needs_right_lists() {
    use Refusal::{MissingParameter, UnexpectedType, UnsupportedAlgorithm};
    let name = ("type", Text("public-key"));
    let pair = |first, second| only(named(&[first, second]));
    refused(&[
        (4, List(vec![]), UnsupportedAlgorithm),
        (4, only(kind("public-key", -8)), UnsupportedAlgorithm),
        (4, only(kind("other", -7)), UnsupportedAlgorithm),
        (
            4,
            List(vec![kind("public-key", -7), Number(1)]),
            UnexpectedType,
        ),
        (
            4,
            only(named(std::slice::from_ref(&name))),
            MissingParameter,
        ),
        (4, only(named(&[("alg", Number(-7))])), MissingParameter),
        (
            4,
            pair(("alg", Text("ES256")), name.clone()),
            UnexpectedType,
        ),
        (
            4,
            pair(("alg", Number(-7)), ("type", Number(1))),
            UnexpectedType,
        ),
        (5, Number(1), UnexpectedType),
        (5, only(Number(1)), UnexpectedType),
        (5, only(named(&[name])), MissingParameter),
        (5, only(id(Bytes(&[1]))), MissingParameter),
        (5, only(id(Number(1))), UnexpectedType),
        (
            5,
            pair(("id", Bytes(&[1])), ("type", Number(1))),
            UnexpectedType,
        ),
    ]);
}

#[test]
fn a_new_passkey_needs_right_options_and_no_token() {
    use Refusal::{InvalidOption, InvalidParameter, MissingParameter, UnexpectedType};
    let option = |name, value| named(&[(name, value)]);
    refused(&[
        (7, Number(1), UnexpectedType),
        (7, option("rk", Number(1)), UnexpectedType),
        (7, option("up", Number(1)), UnexpectedType),
        (7, option("uv", Number(1)), UnexpectedType),
        (7, option("up", Bool(false)), InvalidOption),
        (8, Bytes(&[1; 16]), MissingParameter),
    ]);
    let token = with(with(make(), 8, Some(Bytes(&[1; 16]))), 9, Some(Number(2)));
    assert_eq!(Request::read(&message(1, &token)), Err(InvalidParameter));
}

#[test]
fn only_names_that_browsers_write_reach_a_person() {
    let long = "a".repeat(253);
    for name in ["example.org", "localhost", "xn--bcher-kva.example", &long] {
        assert!(signed(1, Some(Text(name))).is_ok(), "{name}");
    }
    let longer = "a".repeat(254);
    let wrong = [
        "",
        "Example.org",
        "bücher.example",
        "a b",
        "a\n",
        "a/b",
        "<b>",
        "a_b",
        &longer,
    ];
    for name in wrong {
        assert_eq!(
            signed(1, Some(Text(name))),
            Err(Refusal::InvalidParameter),
            "{name}"
        );
    }
}

#[test]
fn a_sign_in_is_asked_for() {
    let allow = List(vec![passkey("public-key", &[5; 9]), passkey("other", &[6])]);
    let Ok(Request::SignIn(asked)) = signed(3, Some(allow)) else {
        panic!("a right request");
    };
    assert_eq!(
        (asked.client_data, asked.website.as_str()),
        ([7; 32], "example.org")
    );
    assert_eq!((asked.allow, asked.silent), (vec![vec![5; 9]], false));
}

#[test]
fn only_a_silent_look_leaves_the_person_out() {
    let cases = [
        (vec![], false),
        (vec![("up", true)], false),
        (vec![("uv", false)], false),
        (vec![("uv", true)], false),
        (vec![("up", false), ("uv", true)], false),
        (vec![("up", false)], true),
        (vec![("up", false), ("uv", false)], true),
    ];
    for (options, silent) in cases {
        let options: Vec<_> = options
            .into_iter()
            .map(|(name, yes)| (name, Bool(yes)))
            .collect();
        let Ok(Request::SignIn(asked)) = signed(5, Some(named(&options))) else {
            panic!("a right request");
        };
        assert_eq!(asked.silent, silent, "{options:?}");
    }
}

#[test]
fn wrong_requests_to_sign_in_are_refused() {
    use Refusal::{InvalidParameter, MissingParameter, UnexpectedType, UnsupportedOption};
    for number in 1..=2 {
        assert_eq!(signed(number, None), Err(MissingParameter));
        assert_eq!(signed(number, Some(Number(1))), Err(UnexpectedType));
    }
    let cases = [
        (2, Bytes(&[7; 33]), InvalidParameter),
        (3, Number(1), UnexpectedType),
        (5, Number(1), UnexpectedType),
        (5, named(&[("rk", Bool(false))]), UnsupportedOption),
        (6, Bytes(&[1; 16]), MissingParameter),
    ];
    for (number, value, refusal) in cases {
        assert_eq!(
            signed(number, Some(value.clone())),
            Err(refusal),
            "{number} {value:?}"
        );
    }
}

#[test]
fn each_command_is_known_or_refused_by_its_error() {
    assert_eq!(Request::read(&[4]), Ok(Request::About));
    assert_eq!(Request::read(&[8]), Ok(Request::Next));
    assert_eq!(Request::read(&[7]), Err(Refusal::NotAllowed));
    for unknown in [
        &[][..],
        &[0],
        &[3],
        &[6],
        &[9],
        &[0x0A],
        &[0x0B],
        &[0x41],
        &[0xFF],
    ] {
        assert_eq!(Request::read(unknown), Err(Refusal::InvalidCommand));
    }
    for command in [1, 2] {
        assert_eq!(Request::read(&[command]), Err(Refusal::InvalidCbor));
        assert_eq!(
            Request::read(&[command, 0x80]),
            Err(Refusal::UnexpectedType)
        );
    }
    assert_eq!(Refusal::OperationDenied.message(), [0x27]);
}

/// The map in an answer that says "fine".
fn fine(message: &[u8]) -> Value<'_> {
    assert_eq!(message[0], 0);
    Value::read(&message[1..]).expect("the form of CTAP")
}

#[test]
fn it_says_what_it_can_do() {
    let about = answer::about();
    let about = fine(&about);
    let options = named(&[("rk", Bool(true)), ("up", Bool(true)), ("uv", Bool(true))]);
    let expected = [
        (1, List(vec![Text("FIDO_2_0")])),
        (3, Bytes(&AAGUID)),
        (4, options),
        (5, Number(7609)),
    ];
    let entry = |(number, value)| (Number(number), value);
    assert_eq!(about, Value::map(expected.map(entry).to_vec()));
}

#[test]
fn a_new_passkey_is_handed_over() {
    let (id, point) = ([3; 32], ([1; 32], [2; 32]));
    let data = answer::made(
        &[9; 32],
        NewKey {
            id: &id,
            point: &point,
        },
    );
    assert_eq!(
        (&data[..32], data[32], &data[33..37]),
        (&[9; 32][..], 0x45, &[0; 4][..])
    );
    assert_eq!((&data[37..53], &data[53..55]), (&AAGUID[..], &[0, 32][..]));
    assert_eq!(data[55..87], id);
    // The example of RFC 9052 for a key on P-256, with our numbers.
    let start = [0xA5, 1, 2, 3, 0x26, 0x20, 1, 0x21, 0x58, 32];
    assert_eq!((&data[87..97], &data[97..129]), (&start[..], &[1; 32][..]));
    assert_eq!(
        (&data[129..132], &data[132..]),
        (&[0x22, 0x58, 32][..], &[2; 32][..])
    );
    let message = answer::make(&data, &[8; 70]);
    let map = fine(&message);
    assert_eq!(map.get(&Number(1)), Some(&Text("packed")));
    assert_eq!(map.get(&Number(2)), Some(&Bytes(&data)));
    let proof = named(&[("alg", Number(-7)), ("sig", Bytes(&[8; 70]))]);
    assert_eq!(map.get(&Number(3)), Some(&proof));
}

#[test]
fn a_sign_in_says_whether_the_person_was_asked() {
    let asked = answer::signed_in(&[9; 32], Person::Verified);
    let silent = answer::signed_in(&[9; 32], Person::NotAsked);
    assert_eq!((asked.len(), asked[32], silent[32]), (37, 0x05, 0));
}

#[test]
fn names_stay_here_until_the_person_was_asked() {
    let (name, display_name) = (Some("anna".to_owned()), None);
    let user = User {
        id: vec![1],
        name,
        display_name,
    };
    let (user, count) = (Some(&user), Some(2));
    let account = Account {
        id: &[3; 32],
        user,
        count,
    };
    let message = answer::sign_in(account, Person::Verified, &[1], &[2]);
    let map = fine(&message);
    assert_eq!(map.get(&Number(1)), Some(&passkey("public-key", &[3; 32])));
    assert_eq!(map.get(&Number(2)), Some(&Bytes(&[1])));
    assert_eq!(map.get(&Number(3)), Some(&Bytes(&[2])));
    let names = named(&[("id", Bytes(&[1])), ("name", Text("anna"))]);
    assert_eq!(map.get(&Number(4)), Some(&names));
    assert_eq!(map.get(&Number(5)), Some(&Number(2)));

    let message = answer::sign_in(account, Person::NotAsked, &[1], &[2]);
    assert_eq!(
        fine(&message).get(&Number(4)),
        Some(&named(&[("id", Bytes(&[1]))]))
    );
    let (user, count) = (None, None);
    let account = Account {
        user,
        count,
        ..account
    };
    let message = answer::sign_in(account, Person::Verified, &[1], &[2]);
    let map = fine(&message);
    assert_eq!((map.get(&Number(4)), map.get(&Number(5))), (None, None));
}
