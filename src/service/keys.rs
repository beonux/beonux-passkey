// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Making passkeys and signing with them, for a person who is known.

use crate::ctap::answer::{self, Account, NewKey, Person};
use crate::ctap::{Made, Refusal, SignIn};
use crate::list::{Kept, List, Passkey, Store};
use crate::tpm::{self, Key, Tpm};
use std::io;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// What a browser wants a yes for.
pub enum Wish {
    /// A new passkey.
    Make(Made),
    /// A signature.
    SignIn(SignIn),
}

/// The accounts that are still to be offered after the first one.
pub struct Rest {
    /// The next one is the last.
    passkeys: Vec<Passkey>,
    client_data: [u8; 32],
}

/// The TPM and the lists.
pub struct Keys {
    /// Makes keys and signs.
    pub tpm: Tpm,
    /// Keeps them.
    pub store: Arc<Store>,
}

/// Why a wish was not fulfilled.
pub enum Failed {
    /// The browser gets this answer.
    Refused(Refusal),
    /// Something broke; the journal says what.
    Broken(String),
}

impl From<Refusal> for Failed {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Broken(error.to_string())
    }
}

impl From<tpm::Error> for Failed {
    fn from(error: tpm::Error) -> Self {
        Self::Broken(error.to_string())
    }
}

impl From<Failed> for Refusal {
    fn from(failed: Failed) -> Self {
        match failed {
            Failed::Refused(refusal) => refusal,
            Failed::Broken(why) => {
                eprintln!("beonux-passkeyd: {why}");
                Self::Other
            }
        }
    }
}

impl Keys {
    /// The answer that needs no person: there is no passkey for the website,
    /// the browser only looks whether there is one, or no new one can be kept.
    pub fn at_once(&mut self, owner: u32, wish: &Wish) -> Result<Option<Vec<u8>>, Failed> {
        let asked = match wish {
            Wish::Make(_) => return self.own(owner).map(|_| None),
            Wish::SignIn(asked) => asked,
        };
        let passkeys = self.found(owner, asked)?;
        if !asked.silent {
            return Ok(None);
        }
        let first = &passkeys[0];
        let signed = self.sign(first, &asked.client_data, Person::NotAsked)?;
        Ok(Some(signed.answer(first, false, None, Person::NotAsked)))
    }

    /// Makes a passkey and keeps it.
    pub fn make(&mut self, owner: u32, made: Made) -> Result<Vec<u8>, Failed> {
        let mut list = self.own(owner)?;
        if list.knows(&made.website, &made.exclude) {
            return Err(Refusal::CredentialExcluded.into());
        }
        let (passkey, answer) = self.new_passkey(made)?;
        list.add(passkey).map_err(|_| Refusal::KeyStoreFull)?;
        self.store.write(owner, &list)?;
        Ok(answer)
    }

    /// Makes a passkey and the answer about it.
    fn new_passkey(&mut self, made: Made) -> Result<(Passkey, Vec<u8>), Failed> {
        let key = self.tpm.make()?;
        // The number of a passkey is the hash of its public key.
        let point = key.point();
        let hash = |point: ([u8; 32], _)| {
            let id = self.tpm.hash(&[point.0, point.1].concat());
            id.map(|id| (point, id))
        };
        let (point, id) = point.and_then(hash)?;
        let website = self.tpm.hash(made.website.as_bytes())?;
        let new = NewKey {
            id: &id,
            point: &point,
        };
        let data = answer::made(&website, new);
        let signature = self.signature(&key, &data, &made.client_data)?;
        let passkey = Passkey {
            id,
            website: made.website,
            user: made.user,
            key,
            discoverable: made.discoverable,
            made: seconds(),
        };
        Ok((passkey, answer::make(&data, &signature)))
    }

    /// Signs in with the newest passkey, and gives the others.
    pub fn sign_in(
        &mut self,
        owner: u32,
        asked: &SignIn,
    ) -> Result<(Vec<u8>, Option<Rest>), Failed> {
        let mut passkeys = self.found(owner, asked)?;
        // The website named its passkeys: one of them is enough.
        let named = !asked.allow.is_empty();
        if named {
            passkeys.truncate(1);
        }
        let first = passkeys.remove(0);
        let count = (!passkeys.is_empty()).then_some(passkeys.len() as u32 + 1);
        let signed = self.sign(&first, &asked.client_data, Person::Verified)?;
        let answer = signed.answer(&first, !named, count, Person::Verified);
        passkeys.reverse();
        let client_data = asked.client_data;
        let rest = count.map(|_| Rest {
            passkeys,
            client_data,
        });
        Ok((answer, rest))
    }

    /// Signs in with the next account.
    pub fn next(&mut self, rest: &mut Rest) -> Result<Vec<u8>, Failed> {
        let next = rest.passkeys.pop().ok_or(Refusal::NotAllowed)?;
        let signed = self.sign(&next, &rest.client_data, Person::Verified)?;
        Ok(signed.answer(&next, true, None, Person::Verified))
    }

    /// The list to add to. There is none while the passkeys of an earlier
    /// account wait for a decision.
    fn own(&self, owner: u32) -> Result<List, Failed> {
        match self.store.read(owner)? {
            Kept::Own(list) => Ok(list),
            Kept::Earlier => Err(Refusal::NotAllowed.into()),
        }
    }

    /// One passkey or more.
    fn found(&self, owner: u32, asked: &SignIn) -> Result<Vec<Passkey>, Failed> {
        let list = match self.store.read(owner)? {
            Kept::Own(list) => list,
            Kept::Earlier => return Err(Refusal::NoCredentials.into()),
        };
        let found = list.find(&asked.website, &asked.allow);
        if found.is_empty() {
            return Err(Refusal::NoCredentials.into());
        }
        Ok(found.into_iter().cloned().collect())
    }

    fn sign(
        &mut self,
        passkey: &Passkey,
        client_data: &[u8; 32],
        person: Person,
    ) -> Result<Signed, Failed> {
        let website = self.tpm.hash(passkey.website.as_bytes())?;
        let data = answer::signed_in(&website, person);
        let signature = self.signature(&passkey.key, &data, client_data)?;
        Ok(Signed { data, signature })
    }

    fn signature(
        &mut self,
        key: &Key,
        data: &[u8],
        client_data: &[u8; 32],
    ) -> Result<Vec<u8>, Failed> {
        let digest = self.tpm.hash(&[data, client_data].concat())?;
        Ok(self.tpm.sign(key, &digest)?.der())
    }
}

struct Signed {
    data: Vec<u8>,
    signature: Vec<u8>,
}

impl Signed {
    fn answer(&self, of: &Passkey, named: bool, count: Option<u32>, person: Person) -> Vec<u8> {
        let account = Account {
            id: &of.id,
            user: named.then_some(&of.user),
            count,
        };
        answer::sign_in(account, person, &self.data, &self.signature)
    }
}

fn seconds() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}
