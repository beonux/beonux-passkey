# Beonux Passkey Agent Instructions

beonux-passkey is not part of the launch of 0.0.1. Nothing in the image depends on it.

- **Versioning:** Starts at `0.0.1` and increments by `0.0.1`.
- **Branching:** Work on `feat/v<next-version>`; `main` stays empty until PR merge.
- **Design:** `docs/DESIGN.md` says what must hold. Change it before the code when they differ.
- **Verification:** Run `make test`, `make coverage`, `make lean` and `make anneal`, and name what you did not run.
- **The chip:** Tests use `swtpm`. Never open the TPM of the computer in a test.
- **Dependencies:** None. A new one needs the owner's yes by name. Approved for the tests only: `swtpm`, `libfuzzer-sys`.
- **Proofs:** `sorry`, `admit`, `axiom` and `native_decide` stay out. Say "proved" only for what a theorem in `proofs/` states.
