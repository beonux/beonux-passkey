<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Plan of beonux-passkey

As of 30 December 2026, for version 0.0.1: signing in to websites, and nothing else. Nothing is released yet.

## Done

| Step | What it is | Shown by |
| :--- | :--- | :--- |
| 1 | The language of the TPM: make a key, load it, hash and sign | [tpm.rs](../tests/tpm.rs) and [answers.rs](../tests/answers.rs), against `swtpm` |
| 2 | The language of the browser: CBOR, CTAP HID and CTAP 2.0 | [cbor.rs](../tests/cbor.rs), [hid.rs](../tests/hid.rs), [ctap.rs](../tests/ctap.rs), `make fuzz` |
| 3 | The list, written whole or not at all, one owner for each entry | [list.rs](../tests/list.rs), [List.lean](../proofs/PasskeyProofs/List.lean) |
| 4 | The question through polkit, and its end when the session changes | [person.rs](../tests/person.rs); in a test machine: yes, cancel, no answer, a second question at once, another screen, a name of 253 characters |
| 5 | The service, with its user and its limits | [service](../tests/service/main.rs); in a test machine: a new passkey, a sign-in, a second account, a silent look, a cancelled request, a browser that closes, a second person at the screen, the sign-in screen |
| 6 | Chrome and Firefox | in a test machine, both from Flathub; and in an image of Beonux on webauthn.io with Chrome, with a sign-in after a restart; on 1 January 2027 also with a real security key beside this one, a YubiKey: a new passkey on it, and a sign-in with it |
| 7 | The page in System Settings, and the end of a list with its account | in an image of Beonux with Chrome and a TPM in software, in English and French |
| 8 | `make install`, recipes for Arch and Debian, a manual page | `make verify-install`, [PACKAGING.md](PACKAGING.md) |

## Left

| What | Why it is open |
| :--- | :--- |
| A real computer with a real TPM | every test so far used a TPM in software |
| A real security key beside this one in Firefox | tried in Chrome only |
| A fingerprint reader | not tried |
| A real power cut | tests cut the writing and fill the disk |

## What the owner decides

- Whether it stays in 0.0.1. It does only if a real sign-in on a website works on a real computer.
- The release. [release.yml](../.github/workflows/release.yml) builds one on trial; a signed tag makes a draft.
- crates.io. `publish = false` stays in Cargo.toml until the whole family is released together.
- The proposal to [credentialsd](https://github.com/linux-credentials/credentialsd), once this is finished and tested.

## Not in the first version

Copies of passkeys on other computers, the PRF extension, and signing in to the computer itself.
