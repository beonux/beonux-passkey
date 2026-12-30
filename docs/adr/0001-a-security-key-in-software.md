<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0001: A security key made in software

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decided by:** Sebastien Rousseau

## Context

A browser on Linux finds passkeys on a security key over USB, or on a phone. We know of no way that both Chrome and Firefox use today to ask a program of the system for one. [credentialsd](https://github.com/linux-credentials/credentialsd) is a project that works on that.

## Decision

A service of its own shows Linux a security key, through `/dev/uhid`, and speaks CTAP 2.0. We build it completely ourselves, and propose what we learned to credentialsd when it is finished and tested.

## What follows

- Chrome and Firefox work today, without a change and without an extension.
- For a browser a click and a password look the same, so the service itself has to ask the person, each time.
- Every program of the person can talk to the key, as it can to one of plastic. The question on the screen is what stops it.
- When browsers learn to ask the system, the list, the TPM and the question can stay. Only the part that plays the key would go.
