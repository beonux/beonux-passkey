// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The list of passkeys, and the files it is kept in.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod accounts;

use accounts::{accounts, home};
use beonux_passkey::cbor::Value;
use beonux_passkey::ctap::User;
use beonux_passkey::list::{Accounts, Full, Kept, List, Passkey, Store, MOST};
use beonux_passkey::tpm::Key;
use std::io::ErrorKind;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::time::Duration;
use std::{env, fs, process, thread};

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

/// A computer with accounts, in a folder of its own, which goes away again.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("beonux-passkey-{}-{name}", process::id()));
        fs::create_dir_all(folder.join("lists")).expect("a folder for the lists");
        Self(folder)
    }

    fn store(&self, owners: &[u32]) -> Store {
        let accounts = Accounts::at(accounts(&self.0, owners));
        Store::open(self.0.join("lists"), accounts).expect("the folder is there")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join("lists").join(name)
    }

    fn passwd(&self, text: &str) {
        fs::write(self.0.join("passwd"), text).expect("the accounts");
    }

    /// A new home folder in the place of the old one.
    fn new_home(&self, owner: u32) {
        let home = home(&self.0, owner);
        fs::remove_dir(&home).expect("the old home");
        // Later than the old one, whatever the clock of the disk can tell.
        thread::sleep(Duration::from_millis(20));
        fs::create_dir(&home).expect("a new home");
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn own(store: &Store, owner: u32) -> List {
    match store.read(owner).expect("a list") {
        Kept::Own(list) => list,
        Kept::Earlier => panic!("a list of an earlier account"),
    }
}

/// The kind of the error, and that the list is still there.
fn refused(folder: &Folder, store: &Store, owner: u32) -> ErrorKind {
    assert!(folder.file(&format!("{owner}.list")).exists());
    store.read(owner).expect_err("no list").kind()
}

#[test]
fn each_person_has_a_list_of_their_own() {
    let folder = Folder::new("own");
    let others = [0, 1, 100, 1001, 10_000];
    let store = folder.store(&[1000, 1, 100, 1001, 10_000]);
    let mine = list(&[passkey(1, "one.example", 1, true)]);
    store.write(1000, &mine).expect("the list is written");
    assert_eq!(own(&store, 1000), mine);
    for other in &others[1..] {
        assert_eq!(own(&store, *other), List::default());
    }
    let file = fs::metadata(folder.file("1000.list")).expect("the file");
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
    assert_eq!(
        fs::read_dir(folder.0.join("lists"))
            .expect("the folder")
            .count(),
        1
    );
}

#[test]
fn a_write_that_was_cut_leaves_the_old_list() {
    let folder = Folder::new("cut");
    let (store, new) = (folder.store(&[7]), folder.file("7.new"));
    let old = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &old).expect("the list is written");
    // A power cut while the new file was written.
    fs::write(&new, [0xA2, 1]).expect("a part of a file");
    assert_eq!(own(&store, 7), old);
    // The next write does not mind.
    store
        .write(7, &List::default())
        .expect("the list is written");
    assert_eq!(own(&store, 7), List::default());
}

#[test]
fn a_write_that_fails_leaves_the_old_list() {
    let folder = Folder::new("fails");
    let (store, new) = (folder.store(&[7]), folder.file("7.new"));
    let old = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &old).expect("the list is written");
    // The disk is full; then the disk says that nothing can be kept safe.
    for device in ["/dev/full", "/dev/null"] {
        symlink(device, &new).expect("a link");
        assert!(store.write(7, &List::default()).is_err(), "{device}");
        fs::remove_file(&new).expect("the link goes");
        assert_eq!(own(&store, 7), old);
    }
    fs::create_dir(&new).expect("something in the way");
    assert!(store.write(7, &List::default()).is_err());
    assert_eq!(own(&store, 7), old);
}

#[test]
fn what_cannot_be_read_is_not_an_empty_list() {
    let folder = Folder::new("read");
    let store = folder.store(&[7, 8]);
    for damaged in ["damaged", "cut there", "longer than the mark, but damaged"] {
        fs::write(folder.file("7.list"), damaged).expect("a file");
        assert_eq!(refused(&folder, &store, 7), ErrorKind::InvalidData);
    }
    fs::create_dir(folder.file("8.list")).expect("a folder in its place");
    assert!(store.read(8).is_err());
    assert!(store.write(8, &List::default()).is_err());
    assert!(store.erase(8).is_err());
    assert!(store.adopt(7).is_err());
    let nobody = store.read(9).expect_err("there is no such account");
    assert_eq!(nobody.kind(), ErrorKind::NotFound);
    // The account is gone, but its list does not go.
    folder.passwd("root:x:0:0::/root:/bin/sh\n");
    fs::remove_file(folder.file("7.list")).expect("the file");
    assert!(store.tidy().is_err());
    fs::remove_dir_all(folder.0.join("lists")).expect("the folder");
    assert!(store.tidy().is_err());
    let nothing = Store::open(folder.0.join("nothing"), Accounts::at("passwd".into()));
    assert!(nothing.is_err());
}

#[test]
fn only_a_whole_list_of_accounts_erases() {
    let folder = Folder::new("whole");
    let store = folder.store(&[7]);
    let mine = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &mine).expect("the list is written");
    let root = "root:x:0:0::/root:/bin/sh\n";
    for text in [
        "",
        "\n",
        "other:x:8:8::/:/bin/sh\n",
        "root:x:0:0::/root:/bin/sh",
        &format!("{root}other:x:8:8:"),
        &format!("{root}other:x:8:8:\n"),
        &format!("{root}other:x:eight:8::/:/bin/sh\n"),
        &format!("{root}\nother:x:8:8::/:/bin/sh\n"),
    ] {
        folder.passwd(text);
        let error = store.tidy().expect_err(text);
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(refused(&folder, &store, 7), ErrorKind::InvalidData);
    }
    fs::remove_file(folder.0.join("passwd")).expect("the accounts");
    assert!(store.tidy().is_err());
    assert_eq!(refused(&folder, &store, 7), ErrorKind::NotFound);
    // The account is back: nothing was lost.
    let store = folder.store(&[7]);
    store.tidy().expect("all is well");
    assert_eq!(own(&store, 7), mine);
    folder.passwd(root);
    store.tidy().expect("the account is gone");
    assert!(!folder.file("7.list").exists());
}

#[test]
fn a_home_that_is_not_there_keeps_the_list() {
    let folder = Folder::new("mounted");
    let store = folder.store(&[7]);
    let mine = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &mine).expect("the list is written");
    let (home, away) = (home(&folder.0, 7), folder.0.join("away"));
    fs::rename(&home, &away).expect("the disk with the homes is not there");
    store.tidy().expect("the account is there");
    assert_eq!(refused(&folder, &store, 7), ErrorKind::NotFound);
    assert!(store.write(7, &List::default()).is_err());
    assert!(store.remove(7, &[1; 32]).is_err());
    fs::rename(&away, &home).expect("the disk is back");
    assert_eq!(own(&store, 7), mine);
}

#[test]
fn the_passkeys_of_an_earlier_account_are_not_served() {
    let folder = Folder::new("earlier");
    let store = folder.store(&[7]);
    let theirs = list(&[passkey(1, "one.example", 1, true)]);
    store.write(7, &theirs).expect("the list is written");
    // A new account with this number, or a home that came from a backup.
    folder.new_home(7);
    store.tidy().expect("the account is there");
    assert_eq!(store.read(7).expect("a list"), Kept::Earlier);
    assert!(store.remove(7, &[1; 32]).is_err());
    let before = store.changes();
    store.adopt(7).expect("the person may have them");
    assert_ne!(store.changes(), before);
    assert_eq!(own(&store, 7), theirs);
    folder.new_home(7);
    assert!(store.erase(7).expect("the files go"));
    assert_eq!(own(&store, 7), List::default());
    assert!(store.adopt(7).is_err());
    assert!(!store.erase(7).expect("there is nothing"));
}

#[test]
fn an_account_is_its_number_and_not_its_name() {
    let folder = Folder::new("number");
    let store = folder.store(&[7, 8]);
    let of = |id| list(&[passkey(id, "one.example", 1, true)]);
    for owner in [7, 8] {
        let kept = store.write(owner, &of(owner as u8));
        kept.expect("the list is written");
    }
    // Something else in the folder is left alone.
    for other in ["notes", "a.list"] {
        fs::write(folder.file(other), "").expect("a file");
    }
    fs::write(folder.file("9.new"), "").expect("a part of a list");
    // The name of 7 has the number 9 now, with the old home; 8 has a new name.
    let home = |owner| home(&folder.0, owner).display().to_string();
    let root = "root:x:0:0::/root:/bin/sh";
    folder.passwd(&format!(
        "{root}\nperson7:x:9:9::{}:/bin/sh\nnew:x:8:8::{}:/bin/sh\n",
        home(7),
        home(8)
    ));
    store.tidy().expect("one account is gone");
    assert!(!folder.file("7.list").exists());
    assert_eq!(own(&store, 9), List::default());
    assert_eq!(own(&store, 8), of(8));
    assert!(folder.file("notes").exists() && folder.file("a.list").exists());
}
