<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Packaging beonux-passkey

For people who make a package for a distribution. **Please wait with it.** Nothing is released yet, and the service was never tried on a real security chip. The addresses below are those that a release will have. [`pkg/`](../pkg/) has recipes for Arch Linux, Fedora, and Debian and Ubuntu. Before each release, CI builds the package on Debian, Ubuntu, Fedora and Arch Linux, installs it, uses it and takes it away.

## What you take

A release has these files, and `SHA256SUMS` over all of them:

| File | What it is |
| :--- | :--- |
| `beonux-passkey-VERSION.tar.gz` | The source, as Git has it at the tag. It needs no crates, so there is nothing else to fetch |
| `beonux-passkey-VERSION-x86_64-linux.tar.gz`, `-aarch64-linux.tar.gz` | The built files, laid out as below |
| `beonux-passkey-VERSION.spdx.json`, `beonux-passkey-VERSION.cdx.json` | The list of parts, as SPDX and as CycloneDX |
| `PKGBUILD` | The recipe for Arch, with the checksum of this release |

## Check where it comes from

The tag is signed with the owner's key. The keys that count are those of [the owner's account on GitHub](https://github.com/sebastienrousseau.keys).

```sh
git tag -v v0.0.1
sha256sum -c SHA256SUMS
gh attestation verify beonux-passkey-0.0.1.tar.gz --repo beonux/beonux-passkey
```

The last line asks GitHub whether our release workflow built the file.

## Licence

`MIT OR Apache-2.0`, both in `LICENSES/`.

## What it needs

| To build | To run | To test |
| :--- | :--- | :--- |
| Rust 1.85 or later, that of Debian Stable, and make | Linux with `uhid`, systemd, polkit, and a TPM 2.0 | `swtpm` and `openssl` |

- The group `tss` must exist, and must be able to open `/dev/tpmrm0`. On Arch `tpm2-tss` brings it, on Debian `tpm-udev`.
- An agent for polkit must run in the session, as on every desktop. Without one no question appears, and the answer is no.
- The oldest Rust goes up only when a release says so in the changelog.

## Build without a network

```sh
tar xf beonux-passkey-0.0.1.tar.gz
cd beonux-passkey-0.0.1
CARGO_NET_OFFLINE=true make build
make install PREFIX=/usr DESTDIR=/the/folder/of/your/package
```

## Where the files go

| File | Why there |
| :--- | :--- |
| `/usr/lib/beonux/beonux-passkeyd` | The service. The unit names this place, for any `PREFIX` |
| `/usr/lib/systemd/system/beonux-passkey.service` | The unit, with its limits and all paths |
| `/usr/lib/sysusers.d/beonux-passkey.conf` | The user of the service |
| `/usr/lib/udev/rules.d/70-beonux-passkey.rules` | Lets that user, and nobody else, make the security key |
| `/usr/share/polkit-1/actions/org.beonux.passkey.policy` | The questions |
| `/usr/share/man/man8/beonux-passkeyd.8` | The manual page |
| `/usr/share/licenses/beonux-passkey/` | The licences |

`make verify-install` compares an installation with this list. The service keeps its lists in `/var/lib/beonux-passkey`, which systemd makes. **Never remove that folder with the package**: the passkeys in it exist nowhere else.

After the files are there, the user must be made, and systemd and udev must read their files again. pacman does so by itself; the recipe for Debian has a script. The recipes do not turn the service on:

```sh
systemctl enable --now beonux-passkey.service
```

## Tests

`cargo test --frozen` starts a TPM in software and never opens the one of the computer. It needs no rights and no network.
