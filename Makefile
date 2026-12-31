# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

# make test      everything that must pass before a push; CI runs the same
# make install   put the service, what the system needs for it and the manual page under DESTDIR
# make coverage  every line, function and region is reached by a test
# make bench     how long each public step takes
# make seeds     every kept input once through its fuzz target, with normal Rust
# make fuzz      build the fuzz target and run it for a minute (nightly)
# make lean      what is proved about the rules, checked by Lean
# make anneal    what is proved about the compiled Rust, checked by Anneal
# make licences  every file names its licence (reuse)

.PHONY: uninstall check test build install verify-install fmt lint doc deny complexity dependencies names pages coverage bench seeds fuzz lean anneal licences clean
PREFIX ?= /usr
DESTDIR ?=

test: check seeds
	@cargo test --locked

build:
	@cargo build --release --locked

# systemd, polkit and udev look in these folders, so there is no other prefix.
install: build
	@install -Dm0755 target/release/beonux-passkeyd "$(DESTDIR)$(PREFIX)/lib/beonux/beonux-passkeyd"
	@install -Dm0644 data/beonux-passkey.service "$(DESTDIR)$(PREFIX)/lib/systemd/system/beonux-passkey.service"
	@sed -i 's|^ExecStart=/usr/|ExecStart=$(PREFIX)/|' "$(DESTDIR)$(PREFIX)/lib/systemd/system/beonux-passkey.service"
	@install -Dm0644 data/beonux-passkey.sysusers "$(DESTDIR)$(PREFIX)/lib/sysusers.d/beonux-passkey.conf"
	@install -Dm0644 data/70-beonux-passkey.rules "$(DESTDIR)$(PREFIX)/lib/udev/rules.d/70-beonux-passkey.rules"
	@install -Dm0644 data/org.beonux.passkey.policy "$(DESTDIR)$(PREFIX)/share/polkit-1/actions/org.beonux.passkey.policy"
	@install -Dm0644 man/beonux-passkeyd.8 "$(DESTDIR)$(PREFIX)/share/man/man8/beonux-passkeyd.8"
	@install -Dm0644 -t "$(DESTDIR)$(PREFIX)/share/licenses/beonux-passkey" LICENSES/MIT.txt LICENSES/Apache-2.0.txt

uninstall:
	@rm -f "$(DESTDIR)$(PREFIX)/lib/beonux/beonux-passkeyd" \
		"$(DESTDIR)$(PREFIX)/lib/systemd/system/beonux-passkey.service" \
		"$(DESTDIR)$(PREFIX)/lib/sysusers.d/beonux-passkey.conf" \
		"$(DESTDIR)$(PREFIX)/lib/udev/rules.d/70-beonux-passkey.rules" \
		"$(DESTDIR)$(PREFIX)/share/man/man8/beonux-passkeyd.8" \
		"$(DESTDIR)$(PREFIX)/share/polkit-1/actions/org.beonux.passkey.policy"
	@rm -f "$(DESTDIR)$(PREFIX)/share/licenses/beonux-passkey/MIT.txt" \
		"$(DESTDIR)$(PREFIX)/share/licenses/beonux-passkey/Apache-2.0.txt"
	@# A folder goes only when it is empty: what somebody else put there stays.
	@rmdir "$(DESTDIR)$(PREFIX)/share/licenses/beonux-passkey" 2>/dev/null || true

verify-install:
	@rm -rf target/stage
	@$(MAKE) --no-print-directory install PREFIX=/usr DESTDIR="$(CURDIR)/target/stage"
	@python3 -I scripts/check_install.py target/stage
	@touch target/stage/usr/share/licenses/beonux-passkey/of-somebody-else
	@$(MAKE) --no-print-directory uninstall PREFIX=/usr DESTDIR="$(CURDIR)/target/stage"
	@rm target/stage/usr/share/licenses/beonux-passkey/of-somebody-else # it stayed, or this fails
	@$(MAKE) --no-print-directory uninstall PREFIX=/usr DESTDIR="$(CURDIR)/target/stage"
	@python3 -I scripts/check_install.py target/stage --gone
	@test ! -e target/stage/usr/share/licenses/beonux-passkey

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
	@python3 -I scripts/check_links.py
	@python3 -I scripts/check_form.py
	@python3 -B -m unittest discover -q -s tests
	@python3 -I scripts/check_versions.py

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
