# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

# make test      everything that must pass before a push; CI runs the same
# make coverage  every line, function and region is reached by a test
# make bench     how long each public step takes
# make seeds     every kept input once through its fuzz target, with normal Rust
# make fuzz      build the fuzz target and run it for a minute (nightly)
# make lean      what is proved about the rules, checked by Lean
# make anneal    what is proved about the compiled Rust, checked by Anneal
# make licences  every file names its licence (reuse)

.PHONY: check test fmt lint doc deny complexity dependencies names pages coverage bench seeds fuzz lean anneal licences clean

test: check seeds
	@cargo test --locked

check: fmt lint doc deny complexity dependencies names pages

fmt:
	@cargo fmt -- --check
	@cargo fmt --manifest-path fuzz/Cargo.toml -- --check

lint:
	@cargo clippy --all-targets --locked -- -D warnings
	@cargo clippy --manifest-path fuzz/Cargo.toml --locked -- -D warnings

doc:
	@RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --locked

deny:
	@cargo deny --locked check

complexity:
	@python3 -I scripts/complexity_check.py

names:
	@python3 -I scripts/check_names.py
	@python3 -I scripts/check_unsafe.py src/page/peer.rs

dependencies:
	@python3 -I scripts/dependency_check.py

pages:
	@python3 scripts/check-readme.py
	@python3 scripts/check-name.py
	@python3 scripts/check-diagrams.py
	@grep -qx "version: $$(sed -n 's/^version = "\(.*\)"$$/\1/p' Cargo.toml | head -1)" CITATION.cff \
		|| { echo "CITATION.cff names another version than Cargo.toml"; exit 1; }

coverage:
	@cargo llvm-cov --locked --fail-under-lines 100 --fail-under-functions 100 --fail-under-regions 100

bench:
	@cargo bench --locked

seeds:
	@bash scripts/check_seeds.sh

fuzz:
	@for target in answer events list message packets page; do \
		mkdir -p fuzz/found/$$target; \
		cargo +nightly fuzz run $$target fuzz/found/$$target fuzz/corpus/$$target -- \
			-max_total_time=20 -max_len=4000 || exit 1; \
	done

lean:
	@! grep -rnwE 'sorry|admit|axiom|native_decide' proofs --include='*.lean' --exclude-dir=.lake
	@PATH="$$HOME/.elan/bin:$$PATH" bash -c 'cd proofs && lake build'

anneal:
	@cargo anneal verify --request proofs/anneal/usable.json
	@cargo anneal verify --request proofs/anneal/silent.json
	@cargo anneal verify --request proofs/anneal/offered.json
	@cargo anneal verify --request proofs/anneal/confirmed.json
	@cargo anneal verify --request proofs/anneal/follows.json
	@cargo anneal verify --request proofs/anneal/gone.json

licences:
	@reuse lint --quiet

clean:
	@cargo clean
