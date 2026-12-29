# beonux-passkey · benchmarks

`make bench` runs each step 99 times and prints the middle one. The first three use `swtpm`, a TPM in software.

| Step | Time |
| :--- | ---: |
| Make a key | 0.96 ms |
| Sign | 0.72 ms |
| Hash 200 bytes | 0.008 ms |
| Read the point of a key | under 0.001 ms |
| Write a signature in DER | under 0.001 ms |
| Read CBOR that names 20 passkeys | 0.004 ms |
| Write the same CBOR | under 0.001 ms |
| Read a request to sign in, 20 passkeys | 0.005 ms |
| Split an answer into packets | under 0.001 ms |
| Join a request from packets | under 0.001 ms |
| Answer a sign-in | under 0.001 ms |
| Answer with a new passkey | under 0.001 ms |
| Say what it can do | under 0.001 ms |
| Find a passkey among 1000 | 0.001 ms |
| Read a list of 1000 | 1.0 ms |
| Write a list of 1000 | 0.3 ms |
| Keep a list of 1000 on the disk | 5.0 ms |
| Read a list of 1000 from the disk | 1.0 ms |
| Look for accounts that are gone | 0.004 ms |
| Read a request of the page | under 0.001 ms |
| List 1000 passkeys for the page | 0.6 ms |
| Show a security key | under 0.001 ms |
| Read a message of Linux | under 0.001 ms |
| Write a message to Linux | under 0.001 ms |
| Serve a request that asks nobody | under 0.001 ms |
| Serve one step of waiting | under 0.001 ms |
| Refuse an order of the page, asking who is at the screen | 2.3 ms |

Measured on a Ryzen AI 9 HX 370 on 29 December 2026, while other work ran on the computer. A real chip is slower; it was not measured. Making a key and signing both make the wrapping key again first.
