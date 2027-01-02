<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

<p align="center">
  <img src="https://cloudcdn.pro/beonux-icons/v1/logos/beonux-icons.svg" alt="Beonux b logo" width="128" />
</p>

<h1 align="center">beonux-passkey</h1>

<p align="center">
  Passkeys kept on the computer, for websites. In preparation.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-passkey/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-passkey/ci.yml?style=for-the-badge&amp;logo=github" alt="Build" height="28" /></a>
  <a href="https://github.com/beonux/beonux-passkey/tree/main"><img src="https://img.shields.io/badge/source-v0.0.1-fc8d62?style=for-the-badge&amp;logo=github" alt="Source v0.0.1" height="28" /></a>
  <a href="DEVELOPMENT.md"><img src="https://img.shields.io/badge/docs-guide-4349C8?style=for-the-badge&amp;labelColor=555555&amp;logo=readthedocs" alt="Docs" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/beonux/beonux-passkey"><img src="https://img.shields.io/ossf-scorecard/github.com/beonux/beonux-passkey?style=for-the-badge&amp;label=OpenSSF%20Scorecard&amp;logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="https://www.bestpractices.dev/projects/19068"><img src="https://img.shields.io/cii/percentage/19068?style=for-the-badge&amp;label=OpenSSF%20Best%20Practices&amp;logo=openssf" alt="OpenSSF Best Practices" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg?style=for-the-badge" alt="License: MIT OR Apache-2.0" height="28" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/Rust-1.85-93450a.svg?style=for-the-badge&amp;logo=rust" alt="Rust 1.85 or later" height="28" /></a>
</p>

<p align="center">
  <img src="https://cloudcdn.pro/beonux-shell/v1/images/demo-1200-0.0.1.webp" alt="The Beonux desktop: the launcher and the control centre open, then the colours change from dark to light." width="100%" />
</p>

---

## Contents

**Getting started**

- [Install](#install)
- [Requirements](#requirements)
- [Quick Start](#quick-start)

**The beonux-passkey ecosystem**

- [The beonux-passkey ecosystem](#the-beonux-passkey-ecosystem)

**Reference**

- [Capabilities at a glance](#capabilities-at-a-glance)
- [Ecosystem comparison](#ecosystem-comparison)
- [Benchmarks](#benchmarks)
- [Features](#features)
- [Configuration](#configuration)
- [Examples](#examples)

**Operational**

- [When not to use beonux-passkey](#when-not-to-use-beonux-passkey)
- [Development](#development)
- [Security](#security)
- [Documentation](#documentation)
- [Stability guarantees](#stability-guarantees)
- [License](#license)

---

## Install

The first Beonux release, 0.0.1, contains it, for signing in to websites only. That release is not out yet, so there is nothing to install.

The service works with Chrome and Firefox in a test machine, and [the plan](docs/IMPLEMENTATION-PLAN.md) says what follows. Two things were never tried: a real security chip and a fingerprint reader. A real security key beside it worked in Chrome in a test machine. To read and test the code:

```sh
git clone https://github.com/beonux/beonux-passkey.git
cd beonux-passkey
cargo build --release
```

---

## Requirements

Rust 1.85 or later, the version of Debian Stable, Git and Make. The library uses no other crates. The tests need the programs `swtpm` and `openssl`.

---

## Quick Start

```sh
cargo test
```

The tests start a security chip in software, make keys in it and sign with them. OpenSSL then checks the signatures. They do not touch the chip of your computer.

---

## The beonux-passkey ecosystem

Start with the [Beonux website](https://beonux.com/) for a tour of the desktop, or read the [USB guide](https://github.com/beonux/beonux-core/blob/main/docs/LIVE-ISO.md) to try it on your computer.

| Component | Purpose | Use case |
| :--- | :--- | :--- |
| [beonux.github.io](https://github.com/beonux/beonux.github.io) | The website, beonux.com. | Discover |
| [beonux-wiki](https://github.com/beonux/beonux-wiki) | The handbook, from the first start to troubleshooting. | Discover |
| [beonux-typography](https://github.com/beonux/beonux-typography) | How Beonux uses type, as a website in English and French. | Discover |
| [beonux-core](https://github.com/beonux/beonux-core) | The system image, its installer and its image tests. | Install |
| [beonux-mac](https://github.com/beonux/beonux-mac) | A Mac app that puts Beonux beside macOS. In preparation. | Install |
| [beonux-iso](https://github.com/beonux/beonux-iso) | The earlier builder of a live USB key. Archived: beonux-core does this now. | Install |
| [beonux-calamares](https://github.com/beonux/beonux-calamares) | The earlier graphical installer. Archived: beonux-core does this now. | Install |
| [beonux-shell](https://github.com/beonux/beonux-shell) | The top bar, dock, launcher, control centre and lock screen. | Desktop |
| [beonux-makiniri](https://github.com/beonux/beonux-makiniri) | The window manager of Beonux, and a Mac app with the same layout. | Desktop |
| [beonux-settings](https://github.com/beonux/beonux-settings) | System Settings, one app for every setting. | Desktop |
| [beonux-ai](https://github.com/beonux/beonux-ai) | The offline assistant, off until you turn it on. | Desktop |
| [beonux-fonts](https://github.com/beonux/beonux-fonts) | Beonux Sans, its terminal cut, and fonts for other languages. | Desktop |
| [beonux-icons](https://github.com/beonux/beonux-icons) | The icons, for light and dark. | Desktop |
| [beonux-wallpapers](https://github.com/beonux/beonux-wallpapers) | The wallpapers, each for light and dark. | Desktop |
| [beonux-plymouth](https://github.com/beonux/beonux-plymouth) | The picture while the computer starts. | Desktop |
| [beonux-common](https://github.com/beonux/beonux-common) | The code that the Beonux apps share. In preparation. | Apps |
| [beonux-preview](https://github.com/beonux/beonux-preview) | Pictures and PDF files. In preparation. | Apps |
| [beonux-video](https://github.com/beonux/beonux-video) | Video Player. In preparation. | Apps |
| [beonux-music](https://github.com/beonux/beonux-music) | Audio Player. In preparation. | Apps |
| [beonux-terminal](https://github.com/beonux/beonux-terminal) | Terminal, for people who type commands. In preparation. | Apps |
| [beonux-calculator](https://github.com/beonux/beonux-calculator) | Calculator, with exact fractions, units and a list of sums. In preparation. | Apps |
| [beonux-app-store](https://github.com/beonux/beonux-app-store) | Apps: find and get what does a task. In preparation. | Apps |
| [beonux-calendar](https://github.com/beonux/beonux-calendar) | Calendar, kept in one file on the computer. In preparation. | Apps |
| [beonux-clock](https://github.com/beonux/beonux-clock) | Clock: world times, alarms, a stopwatch and timers. In preparation. | Apps |
| [beonux-qr](https://github.com/beonux/beonux-qr) | QR codes, as a Rust library. | System |
| [beonux-passkey](https://github.com/beonux/beonux-passkey) | Passkeys kept on the computer. In preparation. | System |
| [beonux-decisions](https://github.com/beonux/beonux-decisions) | The rules for updates and for going back, with their proofs. | System |
| [beonux-upgrade](https://github.com/beonux/beonux-upgrade) | Updates: look for one, try it, keep it or go back. | Maintenance |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | Tools that repair a computer that does not start. | Maintenance |
| [beonux-press](https://github.com/beonux/beonux-press) | Pictures, artwork and facts for reviewers. | Project |
| [beonux-inventory](https://github.com/beonux/beonux-inventory) | Search everything that Beonux is made of. | System |
| [beonux-i18n](https://github.com/beonux/beonux-i18n) | The words of every translation, their style rules and one check. | Project |
| [.github](https://github.com/beonux/.github) | The page of the organisation and the rules of the community. | Project |

---

## Capabilities at a glance

| Area | Capability | Status |
| :--- | :--- | :--- |
| Security chip | Make a key, sign, hash | Tested with a chip in software |
| Browser | Read requests, write answers | Tried with Chrome and Firefox in a test machine |
| Browser | Appear as a security key | Tried in a test machine |
| Website | Make a passkey, sign in, and sign in again after a restart | Tried on webauthn.io with Chrome in a test machine |
| Person | Ask for the password | Tried in a test machine |
| Person | Ask for the fingerprint | Not tried yet |
| List | Keep the passkeys of each person apart | Tested with files |
| List | List and remove passkeys through a local socket | Tried in a test machine |
| List | The page in System Settings | Tried in an image of Beonux with a chip in software |

---

## Ecosystem comparison

| Project | Start here for | What you get | What you need |
| :--- | :---: | :---: | :---: |
| beonux-passkey | Reading how it is built | A library for the chip and the browser | Rust |
| linux-id | Passkeys in the chip today | A program of your own user | A TPM 2.0 |
| A security key | Passkeys on several computers | A key to carry | A USB port |

See [the comparison](docs/COMPARISON.md) for the other projects.

---

## Benchmarks

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| Sign once | 0.7 ms | swtpm, Ryzen AI 9 HX 370, 29 December 2026 |

A real chip is slower and was not measured. See [every step](docs/BENCHMARKS.md).

---

## Features

### The chip makes and keeps the keys

Each passkey is a P-256 key of its own, made in the TPM. What comes out is wrapped, and only the same TPM can use it. The TPM also makes the hashes and the signatures, so this code contains no cryptography of its own.

### Answers are not trusted

Every answer of the chip is read up to its end and never past it. A cut or strange answer is an error, and a key that was loaded is taken out of the chip again, also when signing fails.

### Requests are not trusted

What a browser sends is refused unless it is in the one form that CTAP allows. The name of a website may hold only the letters that browsers send, so nothing else reaches the person.

### A service with little power

The service has a user of its own and no rights of the administrator. systemd leaves it two devices, the system bus, one folder and one local socket. It has no network. It reads only the date on which each home folder was made.

### The list survives a power cut

The passkeys of a person are written whole or not at all. The tests cut a write in the middle and fill the disk, and the old list is still there each time. A real power cut was not tried.

### The passkeys of an account end with it

Linux may give the number of a removed account to a new one. The list is erased when its account is gone, and a list from an earlier account waits for the decision of an administrator. Nothing is erased when the list of accounts is cut or a home folder is missing.

### Rules with a proof

[Lean](proofs/PasskeyProofs/) shows on a model:

- Nothing is signed as confirmed without a yes.
- A request from before a change of the person is never served.
- Reading stays inside the answer of the chip.
- No number changes on its way into a signature.
- A message that is cut into packets arrives whole.
- Nobody reaches the list of another person.
- A list is erased only when its account is known to be gone, or when an administrator said so.

[Anneal](proofs/anneal/) checks the compiled Rust of six decisions:

- whether an answer of the chip may be used
- whether a request is only a silent look
- which passkeys a website is offered
- what counts as a yes of the person
- when the next account may follow without a new question
- when an account counts as gone

---

## Configuration

There is nothing to configure.

---

## Examples

```rust
use beonux_passkey::tpm::{Error, Tpm};

fn sign(text: &[u8]) -> Result<Vec<u8>, Error> {
    let device = std::fs::File::options().read(true).write(true).open("/dev/tpmrm0")?;
    let mut tpm = Tpm::new(device);
    let key = tpm.make()?;
    let digest = tpm.hash(text)?;
    Ok(tpm.sign(&key, &digest)?.der())
}
```

This was not tried on a real chip yet.

---

## When not to use beonux-passkey

Do not use it for your accounts yet: it was never tried on a real chip. Use a security key or a phone.

---

## Development

```sh
make test
make coverage
```

[The guide](DEVELOPMENT.md) lists every command and what it needs.

---

## Security

One small file uses `unsafe`, to ask Linux which account is at the other end of the socket. The rest refuses it. The library opens nothing by itself.

The program opens the devices and the folder that it is given, and its socket. It reads the list of accounts and the file that says who sits at the computer. It starts `busctl` to ask who is signed in. [The threat model](docs/THREAT_MODEL.md#what-is-not-stopped) says what passkeys on a computer do not protect from. Use the [security policy](SECURITY.md) for vulnerability reports.

---

## Documentation

- [User manual](docs/USER-MANUAL.md)
- [Architecture](docs/ARCHITECTURE.md), and why it is [a security key in software](docs/adr/0001-a-security-key-in-software.md) and [not tied to the system](docs/adr/0002-not-tied-to-the-system.md)
- [Threat model](docs/THREAT_MODEL.md)
- [Dependencies](docs/DEPENDENCIES.md): what comes from elsewhere, and why
- [Check who signed it](docs/VERIFYING.md): commits, tags and files
- [Decisions](docs/adr/README.md): what was decided, and why
- [Packaging](docs/PACKAGING.md)
- [Plan](docs/IMPLEMENTATION-PLAN.md): what was tried and what is left
- [The socket for System Settings](docs/PAGE.md)
- [Benchmarks](docs/BENCHMARKS.md)
- [How to contribute](CONTRIBUTING.md)
- [Beonux organisation](https://github.com/beonux)

---

## Stability guarantees

None before the first release: everything can change.

---

## License

[MIT or Apache 2.0](LICENSE), at your choice.
