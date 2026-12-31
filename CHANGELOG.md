# Changelog

All notable changes to this project will be documented in this file.

## [0.0.1] - Unreleased

### Highlights

* **Passkeys on your computer**: the security chip makes the keys and signs, and a key never leaves it.
* **Asks each time**: every use asks for the password of the computer, so no website signs you in unseen.
* **Works with Chrome and Firefox**: for the browser it is a security key, so it needs no extension.

### Changes

- `make uninstall` takes away each file by its name, and a folder only when it is empty.
- A release has its list of parts as CycloneDX too, beside SPDX. Tests hold the text of a release, both lists and the form of the pages.
- [COMPARISON.md](docs/COMPARISON.md) has the steps for people who come from another place for passkeys.
- CI checks the form of every page.
- The tests also pass when root runs them, as in the containers that build a package.
- `make install` takes a `PREFIX`, and `make uninstall` takes everything away again.
- A release is described in the layout of the organisation: highlights, changes, checksums. Each package is built, installed,
  used and taken away on Debian, Ubuntu, Fedora and Arch Linux before a release.
- `KEYS.asc` has the owner's keys, and `docs/VERIFYING.md` says how to check a commit, a tag and a file with them.
- `docs/DEPENDENCIES.md` gives the reason for each package from elsewhere, and `make dependencies` fails when one has none. A security
  report gets an answer within 14 days.
- The check for functions that are hard to read measures every Rust and Python file that git knows. It had a list of folders.
- Add the design.
- Add the language of the TPM: make a key, sign, hash.
- Add the language of the browser: packets, CBOR and the requests of CTAP 2.0.
- Add the list of passkeys, one file for each person.
- Add the question to the person, through polkit. The one that erases a passkey names the website and the account.
- Add the service, with its user and its limits in systemd. Each person at the screen gets a new security key.
- Add the socket for System Settings: list and remove passkeys. The list of a removed account is erased, and one from an earlier account waits for an administrator.
- Let Rust 1.85 build the library, the version of Debian Stable.
- Add `make install`, a manual, a manual page, a threat model, recipes for Arch and Debian, and a release on trial with a list of its parts.
