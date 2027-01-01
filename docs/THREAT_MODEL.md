<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Threat model (beonux-passkey)

## What is protected

The private keys with which a person signs in to websites, and the decision to use one. A key must not leave the computer, and no signature may leave without a yes of the person whose key it is.

Three sides are not trusted: whatever sends packets to the security key, whatever connects to the socket, and the answers of the chip. [Figure 1 of the architecture](ARCHITECTURE.md#how-it-is-built) shows them.

## Threats

| # | Threat | What stops it | Shown by |
| :--- | :--- | :--- | :--- |
| T1 | A program copies the keys | They are made in the TPM and are never outside it in the clear. Only the service can read the wrapped ones | `a_key_of_another_tpm_is_refused`, [tpm.rs](../tests/tpm.rs) |
| T2 | A signature without the person | Every one needs a yes through polkit, and an old yes does not count | `nothing_without_yes`, `yes_once` and `yes_after_end` in [Service.lean](../proofs/PasskeyProofs/Service.lean), [main.rs](../tests/service/main.rs) |
| T3 | A person at another computer, or behind the sign-in screen | Only the session in front of the screen is asked | `the_sign_in_screen_and_other_computers_are_nobody`, [person.rs](../tests/person.rs) |
| T4 | A program of the last person keeps the key open | With each change at the screen the security key goes away and a new one comes | `another_person_at_the_screen_gets_a_new_security_key`, [run.rs](../tests/service/run.rs), [Shown.lean](../proofs/PasskeyProofs/Shown.lean) |
| T5 | A website that looks like another one, or like the window | The question shows the whole name on a line of its own, with only the letters that browsers write, and no name of an account | `a_question_of_a_website_names_no_account`, [page.rs](../tests/service/page.rs) |
| T6 | Packets and requests made to break the reader | Everything is refused that is not in the one allowed form | [hid.rs](../tests/hid.rs), [ctap.rs](../tests/ctap.rs), six fuzz targets, [Reader.lean](../proofs/PasskeyProofs/Reader.lean) |
| T7 | A false or damaged chip | Each answer is read to its end and never past it | `a_tpm_that_breaks_at_any_moment_gives_an_error`, [main.rs](../tests/service/main.rs) |
| T8 | One account reads or removes the passkeys of another | Linux says who is at the other end of the socket, and each account has a list of its own | `write_other` in [List.lean](../proofs/PasskeyProofs/List.lean), [socket.rs](../tests/service/socket.rs) |
| T9 | A new account gets the number of a removed one | The list says which home folder it belongs to, and waits for an administrator | [Accounts.lean](../proofs/PasskeyProofs/Accounts.lean) |
| T10 | A program keeps the service busy | Four connections for each account, twelve in all, one question at a time, 64 MB of memory | `one_account_cannot_take_all_connections`, [socket.rs](../tests/service/socket.rs) |
| T11 | The service itself is taken over | It has a user of its own, two devices, the system bus, one folder, one socket, and no network | [beonux-passkey.service](../data/beonux-passkey.service), tried in a test machine |

## What is not stopped

- **Root on the computer** can ask the TPM to sign.
- **A program of the person** can ask for a sign-in, as it can with a USB key. The question then appears and names the website, and the person must refuse.
- **Without disk encryption** a person who takes the disk can read which websites are in the list. They cannot use the keys without this TPM.
- **Somebody at the unlocked computer who knows the password** can sign in.
- **A loss.** The keys are nowhere else. That is not a threat to them, but one to the person: every website needs a second way in.

## What was never tried

A real chip and a fingerprint reader. The tests use `swtpm`, a TPM in software. A real security key beside this one was tried in a test machine with Chrome, not with Firefox.

## Reports

A signature without a yes, or a list that reaches somebody else, is a vulnerability. [SECURITY.md](../SECURITY.md) says how to report it in private.
