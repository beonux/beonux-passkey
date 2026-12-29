# beonux-passkey · benchmarks

`make bench` runs each step 99 times with `swtpm`, a TPM in software, and prints the middle one.

| Step | Time |
| :--- | ---: |
| Make a key | 0.96 ms |
| Sign | 0.72 ms |
| Hash 200 bytes | 0.008 ms |
| Read the point of a key | under 0.001 ms |
| Write a signature in DER | under 0.001 ms |

Measured on a Ryzen AI 9 HX 370 on 29 December 2026, while other work ran on the computer. A real chip is slower; it was not measured. Making a key and signing both make the wrapping key again first.
