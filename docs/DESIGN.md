# Design of beonux-passkey

A passkey replaces the password of a website with a key. Today a person on Beonux keeps that key on a security key or a phone. With beonux-passkey the computer keeps it, inside its security chip (TPM 2.0), and the person confirms each use with the password or the fingerprint of the computer.

This page says what will be built. Nothing of it exists yet, except the trial at the end.

## What must hold

1. No program of the person opens the TPM or `/dev/uhid`.
2. A click alone never counts as proof of who it is. Every new passkey and every sign-in asks for the password or the fingerprint.
3. The private key is made in the TPM and is never outside it in the clear.
4. The question names the website.
5. A person sees and removes only their own passkeys.

## How it is built

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    WEB["<b>Browser</b><br/>runs as the person"]:::ingress
    HID["<b>Security key made in software</b><br/>/dev/uhid"]:::control
    SERVICE["<b>beonux-passkeyd</b><br/>runs as its own user"]:::security
    ASK["<b>polkit</b><br/>password or fingerprint"]:::control
    TPM["<b>TPM 2.0</b><br/>makes the keys and signs"]:::security
    STORE["<b>List of passkeys</b><br/>readable for the service only"]:::storage
    WEB --> HID
    HID --> SERVICE
    SERVICE --> ASK
    SERVICE --> TPM
    SERVICE --> STORE
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. How a website signs a person in - the browser talks to what it sees
as a USB security key, the service asks the person through polkit, and the TPM
signs.

**Legend:** blue runs as the person, amber belongs to the system, green holds
or uses the keys, grey is what is kept. A solid line shows who asks whom.

**Terms & units:** TPM: Trusted Platform Module, the security chip. HID: human
interface device, the way keyboards and security keys talk over USB. polkit:
the part of Linux that asks a person for permission.

### The browser

The service shows the kernel a security key, through `/dev/uhid`. Browsers then need no change. It speaks CTAP 2.0 with a check of the person built in, so the browser asks for no PIN.

### The person

The service asks polkit, for the session in front of the screen, with a rule that wants the person's own password each time and does not remember it. The window, the fingerprint reader and the lock after wrong passwords are those of the system. No password passes through this program.

The rule says no to every session that is not in front of the screen, and to every session from another computer. Only the user of the service may ask polkit this question.

A request ends when the session is no longer in front of the screen.

A long name can deceive: `bank.com.login.example.org` belongs to `example.org`. The window shows the whole name on a line of its own and never cuts it, least of all at the end, which says whose website it is.

### The keys

Each passkey is one P-256 key, made in the TPM. The TPM hands back the private part wrapped under a key that stays inside, and only the service can read the file with it. Hashes and signatures are made by the TPM too, so this program contains no cryptography of its own.

Keys are not tied to the version of the system, so an update does not lose them.

### Seeing and removing

System Settings lists the passkeys of the person and removes them, through a local socket that knows which user is asking. The browser cannot erase them: the command for that is refused.

## What a person must know

- The passkeys stay on this computer. When it breaks, or its TPM is cleared, they are gone. Every website needs a second way in, and the first passkey says so.
- A computer without TPM 2.0 does not offer this.
- Apple T2 Macs have no TPM that Linux can use. They keep security keys and phones.

## What it does not protect from

- Root on the computer can ask the TPM to sign.
- A program of the person can ask for a sign-in, as it can with a USB key. The question then appears and names the website, and the person must refuse.
- Without disk encryption, a person who takes the disk can read which websites are in the list. They cannot use the keys without this TPM.

## Not in the first version

- Copies of passkeys on other computers.
- The PRF extension, with which some password managers unlock.
- A connection to [credentialsd](https://github.com/linux-credentials/credentialsd). It is proposed there when this is finished and tested.

## Dependencies

The program uses no crates. The TPM does the cryptography, and `/dev/tpmrm0` and `/dev/uhid` are files that the standard library reads and writes. To know which user is on the other end of the socket needs one call to the system, in one small file with `unsafe`. The rest forbids it.

Two tools serve the tests only: `swtpm`, a TPM in software, and `libfuzzer-sys`, for fuzzing. Each needs the owner's yes by name.

## Other projects

| Project | What it does | What is different here |
| :--- | :--- | :--- |
| [fidorium](https://crates.io/crates/fidorium) | Rust, keys in the TPM | Runs as the person, confirms with a click |
| [linux-id](https://github.com/matejsmycka/linux-id) | Go, keys in the TPM | Runs as the person, a click unless a fingerprint reader is set up |
| [vauth](https://github.com/ArkTechNWA/vauth) | Rust, keys in the TPM | Runs as the person after its start, looks at the face first |
| [passless](https://crates.io/crates/passless-rs) | Rust, several places for keys | Confirms with a notification |

Read on 29 December 2026 from their own pages, and not tried.

## Steps

Each step ends with tests, and the next one starts when it is green.

1. The language of the TPM: make a key, load it, hash and sign, against `swtpm`.
2. The language of the browser: CBOR and CTAP HID, with fuzzing, for these read what others send.
3. The list of passkeys: written whole or not at all, one owner for each entry.
4. The question through polkit, and the end of a request when the session changes.
5. The service, with its own user and its limits in systemd.
6. Chrome and Firefox in a test machine with a TPM, and the window with a name of 253 characters.
7. The page in System Settings.
8. A real computer.

Lean and Anneal come with the steps they belong to: that no signature leaves without a yes, that an entry never reaches another person, and that the readers never go past the end of what they were given.

## The trial

On 29 December 2026 a short script sent raw commands to `swtpm`. It made a P-256 key, hashed 200 bytes, and signed the hash. OpenSSL accepted the signature. This shows that the TPM can do the cryptography without a library. It was not tried on a real TPM.
