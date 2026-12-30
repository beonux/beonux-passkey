# Development (beonux-passkey)

| Command | What it does | Needs |
| :--- | :--- | :--- |
| `make test` | Format, lints, documentation, licences of crates, complexity, pages, tests | cargo-deny, rust-code-analysis-cli, swtpm, openssl |
| `make coverage` | Fails below 100 percent of lines, functions and regions | cargo-llvm-cov, swtpm, openssl |
| `make bench` | Times each public step | Rust, swtpm |
| `make seeds` | Replays every kept input through its fuzz target | a C++ compiler |
| `make fuzz` | Runs the fuzz target for a minute | nightly Rust, cargo-fuzz |
| `make lean` | Checks the proofs of the rules | Lean, by elan |
| `make anneal` | Checks the proof of the compiled Rust | cargo-anneal, then `cargo anneal setup` |
| `make licences` | Checks that every file names its licence | reuse |

`pre-commit install --hook-type pre-commit --hook-type pre-push` runs the quick checks before each commit and `make test` before each push.

An editor that knows containers opens `.devcontainer`, which has all that these commands need except Lean and the fuzzers.

See `AGENTS.md` for repository rules and versioning (`0.0.1` increments).
