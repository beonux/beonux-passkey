# Design of beonux-passkey

A passkey replaces the password of a website with a key. Today a person on Beonux keeps that key on a security key or a phone. With beonux-passkey the computer keeps it, inside its security chip (TPM 2.0), and the person confirms each use with the password or the fingerprint of the computer.

This page says what will be built. The first six of the steps below exist, and the seventh in part.

## What must hold

1. No program of the person opens the TPM or `/dev/uhid`.
2. A click alone never counts as proof of who it is. Every new passkey and every sign-in asks for the password or the fingerprint.
3. The private key is made in the TPM and is never outside it in the clear.
4. The question names the website. The one that erases a passkey names the account too.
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

In three places it is stricter than CTAP, or different from it:

- "Erase everything" is always refused. CTAP expects it within ten seconds after a USB key is plugged in, and here nothing is plugged in. System Settings removes passkeys.
- The password or the fingerprint is asked for each time, also when the website would be content with a click.
- The name of a website may hold only small letters, digits, dots and dashes, as browsers write it. Anything else is refused before it reaches the window.

The browser hears every tenth of a second that the person is still being asked. The question ends after 60 seconds, when the browser takes the request back, and when no program has the security key open any more.

A no counts for the same request sent again within two seconds. Firefox takes a no for a finger that was not recognised and repeats the request at once, so without this the window would come back each time.

When a website has several accounts here and names none of them, one yes counts for all: the browser lets the person choose. The service gives the next account only to the same program, for the same person, and within 30 seconds.

A browser may look whether a passkey is there without asking the person. That answer says that nobody was asked, so no website accepts it as a sign-in.

### The person

The service asks polkit, for the session in front of the screen, with a rule that wants the person's own password each time and does not remember it. The window, the fingerprint reader and the lock after wrong passwords are those of the system. No password passes through this program.

The rule says no to every session that is not in front of the screen, and to every session from another computer. Only the user of the service may ask polkit this question.

A request ends when the session is no longer in front of the screen, and a yes that arrives after that does not count.

The program asks through `busctl`, a part of systemd. It names a process of the person, their own systemd, and polkit finds the session from it. The line break before the name of the website comes with the question, for polkit keeps only the last line of a text in a policy file. A website chooses the names of its accounts, and could choose one that looks like a part of the window. So a question of a website shows no account, and the question that erases shows only names of letters, digits, single spaces and the signs of an address.

A long name can deceive: `bank.com.login.example.org` belongs to `example.org`. The window shows the whole name on a line of its own and never cuts it, least of all at the end, which says whose website it is.

### The keys

Each passkey is one P-256 key, made in the TPM. The TPM hands back the private part wrapped under a key that stays inside, and only the service can read the file with it. Hashes and signatures are made by the TPM too, so this program contains no cryptography of its own.

Keys are not tied to the version of the system, so an update does not lose them.

### The list

Each person has one file, named after the number of their account. The list is written to a second file, brought to the disk, and then put in the place of the first. After a power cut the file holds the old list or the new one. A damaged file is an error and never counts as an empty list, for the next passkey would then erase the others.

A person can have 1000 passkeys. A new one for the same website and account takes the place of the old one, as CTAP asks.

Linux may give the number of a removed account to a new one. So the file also says when the home folder of its account was made. When the folder of today is another one, the passkeys are not shown, not used and not erased, and no new one is made, until an administrator says whose they are.

The service erases a list by itself in one case only: `/etc/passwd` was read to its end, names root, and does not name the account. Accounts that are not in that file get no passkeys.

### The service

`data/` holds what the system needs: the user, the rights on `/dev/uhid`, the unit for systemd and the rule for polkit. The unit takes away everything but the two devices, the system bus, one folder and one socket. It sees the home folders without being able to write there, for it looks when they were made. The program gets its paths from the unit and opens nothing without them, so that nobody opens a real TPM by accident.

Linux lets only the person in front of the screen open the security key. A program that has it open keeps it, though, also when another person comes to the screen. So with each such change the key goes away, and a new one appears. Requests that were still on the way are thrown away. In a test machine, a program of the first person could look for passkeys of the second one before this was built, and cannot now.

One thread reads from Linux and one takes the connections of the page, for the standard library cannot wait for a file and a clock at once. When a device is gone the program ends, and systemd starts it again. The journal says what broke, and names no website and no account.

### Seeing and removing

System Settings lists the passkeys of the person and removes them, through a local socket that knows which account is asking. Each removal asks for the password or the fingerprint, in a window that names the website. [PAGE.md](PAGE.md) has the words of the socket. The browser cannot erase passkeys: the command for that is refused.

There is one question at a time, for the page or for a browser, so that the person knows what a yes is for. Lists are changed by one thread, one after the other. The threads of the connections only read them, and an account can have four of those at once.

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

The program uses no crates. The TPM does the cryptography, and `/dev/tpmrm0` and `/dev/uhid` are files that the standard library reads and writes. To know which user is on the other end of the socket needs one call to the system, in one small file with `unsafe`. The rest refuses it.

Two tools serve the tests only: `swtpm`, a TPM in software, and `libfuzzer-sys`, for fuzzing. The owner approved both by name on 29 December 2026.

## Other projects

The [comparison](COMPARISON.md) says what is different here.

## Steps

Each step ends with tests, and the next one starts when it is green.

1. The language of the TPM: make a key, load it, hash and sign, against `swtpm`. Built.
2. The language of the browser: CBOR, CTAP HID and the requests of CTAP 2.0, with fuzzing, for these read what others send. Built.
3. The list of passkeys: written whole or not at all, one owner for each entry. Built.
4. The question through polkit, and the end of a request when the session changes. Built, and tried in a test machine with Beonux: yes, cancel, no answer, a second question at once, another screen, and a name of 253 characters.
5. The service, with its own user and its limits in systemd. Built, and tried in a test machine with Beonux and a TPM in software: a new passkey, a sign-in, a second account, a silent look, a cancelled request, a browser that closes, a second person who comes to the screen, and the sign-in screen, where nothing is served. OpenSSL accepted the signatures. A small script stood in for the browser.
6. Chrome and Firefox in a test machine with a TPM, and the window with a name of 253 characters. Tried with both from Flathub: a new passkey, a second account, a choice between the two, a sign-in that names the passkey, and a no. Also Chrome ending during the question, and Cancel in Firefox. OpenSSL accepted the signatures, and the window showed the whole name. The image of Beonux with the service in it was tried too, on webauthn.io with Chrome: a new passkey, a sign-in, a no, a second passkey for the same account, which the website refused, and a sign-in after a restart.
7. The page in System Settings, and the end of a list when its account is removed. The service side is built, and tried in a test machine with Beonux: a list that follows changes, a removal with yes and with no, a page that closes during the question, an account that is not at the screen, a home folder that is missing, an account that is removed and its number given to another, and both decisions about an earlier account. The page is part of [System Settings](https://github.com/beonux/beonux-settings), and was tried in an image of Beonux with Chrome and a TPM in software, in English and French.
8. A real computer.

Lean and Anneal come with the steps they belong to: that no signature leaves without a yes, that an entry never reaches another person, that a list is erased only when its account is known to be gone, and that the readers never go past the end of what they were given.
