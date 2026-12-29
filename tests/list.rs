// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The list of passkeys, and the files it is kept in.

use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::User;
use beonux_passkey::list::{Full, List, Passkey, Store, MOST};
use beonux_passkey::tpm::Key;
use std::io::ErrorKind;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::{env, fs, process};

/// A passkey with the number `id` for `account` at `website`.
fn passkey(id: u8, website: &str, account: u8, discoverable: bool) -> Passkey {
    let name = Some(format!("person {account}"));
    let (private, public) = (vec![id; 126], vec![id; 86]);
    Passkey {
        id: [id; 32],
        website: website.to_owned(),
        user: User {
            id: vec![account],
            name,
            display_name: None,
        },
        key: Key { private, public },
        discoverable,
        made: 1_798_500_000,
    }
}

fn list(passkeys: &[Passkey]) -> List {
    let mut list = List::default();
    for passkey in passkeys {
        list.add(passkey.clone()).expect("there is room");
    }
    list
}

fn found(list: &List, website: &str, allow: &[u8]) -> Vec<u8> {
    let allow: Vec<Vec<u8>> = allow.iter().map(|id| vec![*id; 32]).collect();
    list.find(website, &allow)
        .iter()
        .map(|passkey| passkey.id[0])
        .collect()
}

#[test]
fn a_website_finds_its_own_passkeys_only() {
    let list = list(&[
        passkey(1, "one.example", 1, true),
        passkey(2, "two.example", 1, true),
        passkey(3, "one.example", 2, true),
        passkey(4, "one.example", 3, false),
    ]);
    assert_eq!(found(&list, "one.example", &[]), [3, 1]);
    assert_eq!(found(&list, "one.example", &[4, 1, 2, 9]), [4, 1]);
    assert_eq!(found(&list, "two.example", &[1, 3, 4]), []);
    assert_eq!(found(&list, "example", &[]), []);
    let short = vec![1; 31];
    assert!(list.find("one.example", &[short]).is_empty());
}

#[test]
fn a_known_passkey_is_recognised() {
    let list = list(&[passkey(1, "one.example", 1, true)]);
    assert!(list.knows("one.example", &[vec![9; 32], vec![1; 32]]));
    assert!(!list.knows("two.example", &[vec![1; 32]]));
    assert!(!list.knows("one.example", &[vec![9; 32]]));
    // "Exclude nothing" must not mean "exclude all".
    assert!(!list.knows("one.example", &[]));
}

#[test]
fn a_new_passkey_replaces_the_one_of_the_same_account() {
    let mut list = list(&[
        passkey(1, "one.example", 1, true),
        passkey(2, "one.example", 1, false),
        passkey(3, "one.example", 2, true),
        passkey(4, "two.example", 1, true),
    ]);
    let ids = |list: &List| list.all().iter().map(|one| one.id[0]).collect::<Vec<_>>();
    assert_eq!(list.add(passkey(5, "one.example", 1, true)), Ok(()));
    assert_eq!(ids(&list), [2, 3, 4, 5]);
    // One that needs its number replaces nothing.
    assert_eq!(list.add(passkey(6, "one.example", 1, false)), Ok(()));
    assert_eq!(ids(&list), [2, 3, 4, 5, 6]);
    assert!(list.remove(&[3; 32]) && !list.remove(&[3; 32]));
    assert_eq!(ids(&list), [2, 4, 5, 6]);
}

#[test]
fn a_full_list_takes_no_more_but_still_replaces() {
    let mut full = List::default();
    for number in 0..MOST {
        let mut one = passkey(0, "one.example", 0, true);
        one.id[..8].copy_from_slice(&(number as u64).to_be_bytes());
        one.user.id = number.to_be_bytes().to_vec();
        assert_eq!(full.add(one), Ok(()));
    }
    let before = full.clone();
    assert_eq!(full.add(passkey(9, "two.example", 9, true)), Err(Full));
    assert_eq!(full, before);
    let again = Passkey {
        made: 1,
        ..before.all()[7].clone()
    };
    assert_eq!(full.add(again), Ok(()));
    assert_eq!(full.all().len(), MOST);
}

#[test]
fn a_list_is_read_as_it_was_written() {
    let mut last = passkey(3, "two.example", 1, false);
    last.user = User {
        id: vec![],
        name: None,
        display_name: Some("Zoé".to_owned()),
    };
    let two = list(&[passkey(1, "one.example", 1, true), last]);
    for list in [List::default(), two] {
        assert_eq!(List::read(&list.write()), Some(list));
    }
}

#[test]
fn a_damaged_list_is_refused() {
    let written = list(&[passkey(1, "one.example", 1, true)]).write();
    for end in 0..written.len() {
        assert_eq!(List::read(&written[..end]), None);
    }
    let number = Value::Number;
    let file = |version, passkeys| {
        let entries = vec![(number(1), number(version)), (number(2), passkeys)];
        Value::map(entries).write()
    };
    assert_eq!(
        List::read(&file(1, Value::List(vec![]))),
        Some(List::default())
    );
    assert_eq!(List::read(&file(2, Value::List(vec![]))), None);
    assert_eq!(List::read(&file(1, number(0))), None);
    assert_eq!(List::read(&file(1, Value::List(vec![number(0)]))), None);
    assert_eq!(List::read(&Value::map(vec![]).write()), None);
    let short = Value::map(vec![(number(1), Value::Bytes(&[1; 31]))]);
    assert_eq!(List::read(&file(1, Value::List(vec![short]))), None);
    // Each part of a passkey must be there and of the right kind.
    let id = (number(1), Value::Bytes(&[1; 32]));
    for part in 2..=9 {
        let wrong = Value::map(vec![id.clone(), (number(part), Value::List(vec![]))]);
        assert_eq!(List::read(&file(1, Value::List(vec![wrong]))), None);
    }
}

/// A folder of its own, which goes away again.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("beonux-passkey-{}-{name}", process::id()));
        fs::create_dir_all(&folder).expect("a folder for the lists");
        Self(folder)
    }

    fn store(&self) -> Store {
        Store::open(self.0.clone()).expect("the folder is there")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn each_person_has_a_list_of_their_own() {
    let folder = Folder::new("own");
    let store = folder.store();
    let mine = list(&[passkey(1, "one.example", 1, true)]);
    store.write(1000, &mine).expect("the list is written");
    assert_eq!(store.read(1000).expect("a list"), mine);
    for other in [0, 1, 100, 1001, 10_000] {
        assert_eq!(store.read(other).expect("an empty list"), List::default());
    }
    let file = fs::metadata(folder.0.join("1000.list")).expect("the file");
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::read_dir(&folder.0).expect("the folder").count(), 1);
}

#[test]
fn a_write_that_was_cut_leaves_the_old_list() {
    let folder = Folder::new("cut");
    let (store, new) = (folder.store(), folder.0.join("7.new"));
    let old = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &old).expect("the list is written");
    // A power cut while the new file was written.
    fs::write(&new, [0xA2, 1]).expect("a part of a file");
    assert_eq!(store.read(7).expect("the old list"), old);
    // The next write does not mind.
    store
        .write(7, &List::default())
        .expect("the list is written");
    assert_eq!(store.read(7).expect("the new list"), List::default());
}

#[test]
fn a_write_that_fails_leaves_the_old_list() {
    let folder = Folder::new("fails");
    let (store, new) = (folder.store(), folder.0.join("7.new"));
    let old = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &old).expect("the list is written");
    // The disk is full; then the disk says that nothing can be kept safe.
    for device in ["/dev/full", "/dev/null"] {
        symlink(device, &new).expect("a link");
        assert!(store.write(7, &List::default()).is_err(), "{device}");
        fs::remove_file(&new).expect("the link goes");
        assert_eq!(store.read(7).expect("the old list"), old);
    }
    fs::create_dir(&new).expect("something in the way");
    assert!(store.write(7, &List::default()).is_err());
    assert_eq!(store.read(7).expect("the old list"), old);
}

#[test]
fn what_cannot_be_read_is_not_an_empty_list() {
    let folder = Folder::new("read");
    let store = folder.store();
    fs::write(folder.0.join("7.list"), "damaged").expect("a file");
    let error = store.read(7).expect_err("the file is damaged");
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    fs::create_dir(folder.0.join("8.list")).expect("a folder in its place");
    assert!(store.read(8).is_err());
    assert!(store.write(8, &List::default()).is_err());
    assert!(Store::open(folder.0.join("nothing")).is_err());
}
