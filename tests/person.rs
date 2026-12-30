// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Who is in front of the screen, and their answer. A script stands in for
//! `busctl`; `examples/ask.rs` tries the real one.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod bus;

use beonux_passkey::person::{About, Asking, Bus, Person, Question};
use bus::{Fake, SEAT, YES};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

fn about(website: &str, account: &str) -> About {
    let (website, account) = (website.to_owned(), account.to_owned());
    About { website, account }
}

fn ask(fake: &Fake) -> Asking {
    let person = fake.bus.person().expect("an answer").expect("a person");
    let asking = fake
        .bus
        .ask(&person, Question::SignIn, &about("--help", ""));
    asking.expect("a question")
}

/// The answer, waited for.
fn wait_for(fake: &Fake) -> io::Result<bool> {
    let (mut asking, start) = (ask(fake), Instant::now());
    while start.elapsed() < Duration::from_secs(20) {
        if let Some(yes) = asking.answer(&fake.bus)? {
            return Ok(yes);
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("no answer");
}

#[test]
fn the_person_at_the_seat_is_found() {
    let fake = Fake::new("person");
    let session = "7".to_owned();
    let person = fake.bus.person().expect("an answer");
    assert_eq!(
        person,
        Some(Person {
            owner: 1000,
            session
        })
    );
    fake.set("seat", r#"(so) "" "/""#);
    assert_eq!(fake.bus.person().expect("an answer"), None);
}

#[test]
fn the_real_program_is_the_one_of_the_system() {
    let bus = format!("{:?}", Bus::default());
    assert!(bus.contains("\"/usr/bin/busctl\""), "{bus}");
}

#[test]
fn the_sign_in_screen_and_other_computers_are_nobody() {
    let fake = Fake::new("nobody");
    for (class, remote) in [("greeter", "false"), ("user", "true"), ("manager", "false")] {
        fake.set(
            "session",
            &format!("(uo) 966 \"/x\"\ns \"{class}\"\nb {remote}"),
        );
        assert_eq!(fake.bus.person().expect("an answer"), None, "{class}");
    }
}

#[test]
fn a_strange_answer_is_an_error() {
    let fake = Fake::new("strange");
    for seat in [
        "",
        "s \"7\"",
        "(so) ",
        "(so) \"7",
        "(so) \"7\"",
        "(so) \"7\" ",
        "(so) \"7\" \"/",
    ] {
        fake.set("seat", seat);
        assert!(fake.bus.person().is_err(), "{seat}");
    }
    fake.set("seat", SEAT);
    let sessions = [
        "",
        "u 1000",
        "(uo) 1000",
        "(uo) x \"/\"\ns \"user\"\nb false",
        "(uo) 1000 \"/\"",
        "(uo) 1000 \"/\"\nb false",
        "(uo) 1000 \"/\"\ns \"user\"",
    ];
    for session in sessions {
        fake.set("session", session);
        assert!(fake.bus.person().is_err(), "{session}");
    }
    fs::write(fake.folder.join("session"), [0xFF]).expect("no text");
    assert!(fake.bus.person().is_err());
    fs::remove_file(fake.folder.join("session")).expect("no answer");
    assert!(fake.bus.person().is_err());
    assert!(Bus::with(fake.folder.join("nothing")).person().is_err());
}

#[test]
fn only_a_yes_is_a_yes() {
    let fake = Fake::new("yes");
    let answers = [
        (YES, true),
        ("(bba{ss}) true true 0", false),
        ("(bba{ss}) false true 0", false),
        (
            "(bba{ss}) false false 1 \"polkit.dismissed\" \"true\"",
            false,
        ),
    ];
    for (answer, yes) in answers {
        fake.set("answer", answer);
        assert_eq!(wait_for(&fake).expect("an answer"), yes, "{answer}");
    }
    for answer in [
        "",
        "true false",
        "(bba{ss}) ",
        "(bba{ss}) yes",
        "(bba{ss}) true",
    ] {
        fake.set("answer", answer);
        assert!(wait_for(&fake).is_err(), "{answer}");
    }
    fs::write(fake.folder.join("answer"), [0xFF]).expect("no text");
    assert!(wait_for(&fake).is_err());
    fs::remove_file(fake.folder.join("answer")).expect("no answer");
    assert!(wait_for(&fake).is_err());
}

#[test]
fn polkit_gets_the_whole_question() {
    let fake = Fake::new("whole");
    fake.set("answer", YES);
    assert!(wait_for(&fake).expect("an answer"));
    let said = fs::read_to_string(fake.folder.join("said---")).expect("the words");
    let words: Vec<&str> = said.lines().collect();
    // The name of the website comes after "--", so it is never an option.
    assert_eq!(words[..4], ["--system", "--timeout=infinity", "--", "call"]);
    let subject = "unix-process 3 pid u 1057 start-time t 0 uid i 1000";
    let question = "org.beonux.passkey.sign-in 3 line   website --help account  1 ";
    assert_eq!(words[9..].join(" "), format!("{subject} {question}"));
    let person = fake.bus.person().expect("an answer").expect("a person");
    let mut asking = fake
        .bus
        .ask(
            &person,
            Question::Remove,
            &about("example.org", "anna@example.org"),
        )
        .expect("a question");
    while asking.answer(&fake.bus).expect("an answer").is_none() {}
    let said = fs::read_to_string(fake.folder.join("said---")).expect("the words");
    assert!(said.contains(
        "org.beonux.passkey.remove\n3\nline\n\n\nwebsite\nexample.org\naccount\n\nanna@example.org\n1\n"
    ));
}

/// The website chose the name, so it must not look like a part of the window.
#[test]
fn only_a_plain_name_of_an_account_is_in_the_question() {
    let fake = Fake::new("plain");
    let person = fake.bus.person().expect("an answer").expect("a person");
    let shown = |name: &str| {
        let about = about("example.org", name);
        let asked = fake.bus.ask(&person, Question::Remove, &about);
        let mut asking = asked.expect("a question");
        while asking.answer(&fake.bus).expect("an answer").is_none() {}
        let said = fs::read_to_string(fake.folder.join("said---")).expect("the words");
        said.contains(&format!("\naccount\n\n{name}\n1\n"))
    };
    let plain = [
        "anna1",
        "Zoë O'Neil",
        "a.b+c-d_e@example.org",
        "山田 太郎",
        "Ольга",
    ];
    for name in plain {
        assert!(shown(name), "{name}");
    }
    let odd = [
        "anna\nSign in to bank.example",
        "anna\u{202E}knab",
        "anna\u{200B}",
        "anna  bank.example",
        " anna",
        "anna ",
        "$(website)",
        "<b>anna</b>",
        "anna?",
        "\t",
    ];
    for name in odd {
        assert!(!shown(name), "{name:?}");
    }
}

#[test]
fn a_yes_of_a_person_who_left_does_not_count() {
    let fake = Fake::new("left");
    fake.set("answer", YES);
    fake.set("wait", "");
    let mut asking = ask(&fake);
    assert_eq!(asking.answer(&fake.bus).expect("no answer yet"), None);
    assert!(asking.present(&fake.bus).expect("an answer"));
    fake.set("seat", r#"(so) "8" "/org/freedesktop/login1/session/_38""#);
    assert!(!asking.present(&fake.bus).expect("an answer"));
    fs::remove_file(fake.folder.join("wait")).expect("polkit answers");
    let start = Instant::now();
    let answer = loop {
        match asking.answer(&fake.bus).expect("an answer") {
            None if start.elapsed() < Duration::from_secs(20) => {
                thread::sleep(Duration::from_millis(5));
            }
            answer => break answer,
        }
    };
    assert_eq!(answer, Some(false));
}

#[test]
fn a_yes_does_not_count_when_nobody_can_say_who_is_there() {
    let fake = Fake::new("who");
    fake.set("answer", YES);
    let mut asking = ask(&fake);
    fake.set("seat", "");
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        match asking.answer(&fake.bus) {
            Ok(None) => thread::sleep(Duration::from_millis(5)),
            answer => return assert!(answer.is_err()),
        }
    }
    panic!("no answer");
}

#[test]
fn a_question_goes_away_when_it_is_dropped() {
    let fake = Fake::new("dropped");
    fake.set("wait", "");
    let start = Instant::now();
    drop(ask(&fake));
    assert!(start.elapsed() < Duration::from_secs(10));
    let person = fake.bus.person().expect("an answer").expect("a person");
    for manager in ["", "u 0", "s \"1057\""] {
        fake.set("manager", manager);
        assert!(fake
            .bus
            .ask(&person, Question::Make, &about("one", ""))
            .is_err());
    }
    fake.set("manager", "u 1057");
    fake.set("last", "");
    assert!(fake
        .bus
        .ask(&person, Question::Make, &about("one", ""))
        .is_err());
}

#[test]
fn a_question_needs_somebody_who_is_signed_in() {
    let fake = Fake::new("manager");
    let person = fake.bus.person().expect("an answer").expect("a person");
    fs::remove_file(fake.folder.join("manager")).expect("no answer");
    assert!(fake
        .bus
        .ask(&person, Question::Make, &about("one", ""))
        .is_err());
}
