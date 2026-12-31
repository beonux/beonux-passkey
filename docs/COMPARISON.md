# beonux-passkey · other projects

| Project | What it does | What is different here |
| :--- | :--- | :--- |
| [fidorium](https://crates.io/crates/fidorium) | Rust, keys in the TPM | Runs as the person, confirms with a click |
| [linux-id](https://github.com/matejsmycka/linux-id) | Go, keys in the TPM | Runs as the person, a click unless a fingerprint reader is set up |
| [vauth](https://github.com/ArkTechNWA/vauth) | Rust, keys in the TPM | Runs as the person after its start, looks at the face first |
| [passless](https://crates.io/crates/passless-rs) | Rust, several places for keys | Confirms with a notification |

Read on 29 December 2026 from their own pages, and not tried.

A security key or a phone also keeps passkeys, works on several computers, and works on Beonux as well.

## Coming from a phone, a security key or a password manager

A passkey cannot be taken out of the place where it was made. So you make a new one here for each website, and keep the old one until the new one works:

1. Sign in to the website as before.
2. Open the settings of your account there, and make another passkey. When the browser asks where, choose the security key. Read the name of the website in the window, and type the password of the computer.
3. Sign out, and sign in with the new one.
4. Keep the old one as your second way in. A passkey here is gone when the computer breaks.

A password manager may be asked first by the browser. If its window comes in place of ours, close it, and choose the security key.

## Leaving again

Make a passkey in the new place first, in the same way. Then remove the one here in System Settings, and on the website too.
