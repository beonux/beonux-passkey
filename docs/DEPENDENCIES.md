<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Dependencies

What this repository takes from elsewhere, and why. `make dependencies` fails when a package has no reason here, when a reason is left over, and when a lock file names more packages than [dependency-baseline.txt](../dependency-baseline.txt) allows.

## In the program

None. Everything beyond Rust's standard library is written here.

## Not in the program

| Package | Why it is there |
| :--- | :--- |
| `libfuzzer-sys` | Only for `fuzz/`, never in the program: it feeds the readers made-up input. |

## Something new

A new package needs the maintainer's yes by name, before it is added. The questions are: does the standard library do it, does a package that is already here do it, and how much would it take to write it here?
