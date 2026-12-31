<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0002: Keys are not tied to the version of the system

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decided by:** The author of the code. The owner confirms it with the signed release

## Context

A TPM can tie a key to the measured state of the computer. The key then works only while the same system starts.

A passkey is different. When it is gone, a person is locked out of a website, and nothing on the computer can bring it back.

## Decision

A passkey belongs to the TPM and to nothing else. It works after an update, after a return to an older version, and with another system on the same computer that has the file.

## What follows

- An update never costs a passkey.
- Who starts another system on this computer, and can read the disk, can let the TPM sign. The encryption of the disk stops that.
- A cleared TPM or a broken board still loses every passkey. The manual says so before anything else.
