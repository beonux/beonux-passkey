# Beonux Passkey Agent Instructions

beonux-passkey is part of Beonux 0.0.1, for signing in to websites only. It stays in only if a real sign-in works.

- **Versioning:** Starts at `0.0.1` and increments by `0.0.1`.
- **Release names:** A release is called `beonux-passkey 0.0.1 (Prodigy)`. The name of the series is the one in the `AGENTS.md` of beonux-core. Tags and branches have the number only.
- **Branching:** Work on `feat/v<next-version>`; `main` stays empty until PR merge.
- **Architecture:** `docs/ARCHITECTURE.md` says what must hold. Change it before the code when they differ.
- **Verification:** Run `make test`, `make coverage`, `make lean` and `make anneal`, and name what you did not run.
- **The chip:** Tests use `swtpm`. Never open the TPM of the computer in a test.
- **Dependencies:** None. A new one needs the owner's yes by name. Approved for the tests only: `swtpm`, `libfuzzer-sys`.
- **Proofs:** `sorry`, `admit`, `axiom` and `native_decide` stay out. Say "proved" only for what a theorem in `proofs/` states.
