# Development (beonux-passkey)

| Command | What it does | Needs |
| :--- | :--- | :--- |
| `make test` | Format, lints, documentation, licences of crates, complexity, pages, tests | cargo-deny, rust-code-analysis-cli, swtpm, openssl |
| `make check` | The same without the tests. Each part has a command of its own: `make fmt`, `make lint`, `make doc`, `make deny`, `make complexity`, `make dependencies`, `make names`, `make pages` | cargo-deny, rust-code-analysis-cli |
| `make build` | Builds the service as the packages do | Rust |
| `make install` | Builds it, and puts the service, its unit and the manual page under `DESTDIR` | Rust |
| `make uninstall` | Takes away what `make install` put there, and nothing else | nothing |
| `make clean` | Takes away `target/` | Rust |
| `make verify-install` | Installs into `target/stage`, and compares the files, the unit and the manual page with what they must be | Rust; groff for the layout of the page |
| `scripts/release.sh beonux-passkey source` | Writes the archives of a release into `dist/`, and sends nothing | Rust, Git |
| `make coverage` | Fails below 100 percent of lines, functions and regions | cargo-llvm-cov, swtpm, openssl |
| `make bench` | Times each public step | Rust, swtpm |
| `make seeds` | Replays every kept input through its fuzz target | a C++ compiler |
| `make fuzz` | Runs the fuzz target for a minute | nightly Rust, cargo-fuzz |
| `make lean` | Checks the proofs of the rules | Lean, by elan |
| `make anneal` | Checks the proof of the compiled Rust | cargo-anneal, then `cargo anneal setup` |
| `make licences` | Checks that every file names its licence | reuse |

`pre-commit install --hook-type pre-commit --hook-type pre-push` runs the quick checks before each commit and `make test` before each push.

An editor that knows containers opens `.devcontainer`, which has all that these commands need except Lean and the fuzzers.

## Why 100 percent

The program holds the keys of a person. So the limit of `make coverage` is every line and every region, and not a number below it. With 95 percent, somebody would have to decide with each change which lines may stay out. Those would be the ones for a broken file or a full disk.

A line that no test can reach is written in another way or taken out. The number says only that each line ran. Whether the answer was right is for the tests themselves, the fuzzer and the proofs.

## A release

1. The branch `feat/v<next>` holds everything for the release. Raise `version` in Cargo.toml by 0.0.1; `make pages` names every other file that must follow.
2. Start the workflow Release by hand. It is a trial, and keeps its files for a week.
3. Merge into `main`, and wait until its checks are green.
4. The owner signs and pushes the tag `v<version>`. The workflow checks the signature and makes a draft, and the owner publishes it.

See `AGENTS.md` for repository rules and versioning (`0.0.1` increments).
