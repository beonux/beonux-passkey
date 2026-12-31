<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0003: For websites only, not for the sign-in to the computer

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decided by:** Sebastien Rousseau

## Context

A passkey on this computer could also open the computer itself. But then the key would lie behind the door that it opens: the store can only be read once the person has signed in.

## Decision

1. The service answers websites, and nothing else.
2. The sign-in to the computer stays with the password, a fingerprint or a real security key.
3. Every new passkey and every sign-in to a website asks for the password or the fingerprint again.

## What follows

- Somebody who loses the password of the computer cannot use a passkey of this store to come in.
- A mistake in this service cannot open the computer.
- A real security key is needed by whoever wants to sign in to the computer without a password.
