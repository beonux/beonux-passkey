# The socket for System Settings

System Settings shows a person their passkeys and removes them. It talks to the service through `/run/beonux-passkey/page.sock`, a Unix stream socket. This page is for programs that do the same.

Every program may connect. Linux tells the service which account the program runs as, and the program hears about that account only.

## One request for each connection

A request is one line of UTF-8 text that ends with a line break. It must arrive within a second or so after the connection. Every answer also ends with a line break.

| Request | Answer | Who is asked |
| :--- | :--- | :--- |
| `list` | The passkeys, now and after each change | Nobody |
| `remove ID` | `removed` | The person |
| `keep earlier` | `kept` | An administrator |
| `erase earlier` | `erased` | An administrator |
| `forget NUMBER` | `forgotten` | Nobody. Only root may send it |

Anything else gets `?`.

An account can have four connections open, and all accounts together twelve. One more is closed without an answer.

## The list

`passkeys 2` says how many lines follow. Each has five parts with a tab between them: the ID (64 small hexadecimal digits), the seconds since 1970 when it was made, the website, the name of the account, and the name to show. The newest comes first, and the last two parts may be empty.

Websites choose the names. Line breaks, tabs and characters that turn the direction of the text arrive as `U+FFFD`.

The connection stays open, and the whole answer comes again after each change. Close it when the page closes.

Two answers stand in the place of a list:

- `earlier`: there are passkeys from before the home folder of this account was made. They belong to an earlier account with the same number, or the folder came from a backup. They are not shown, not used and not erased until an administrator decides with `keep earlier` or `erase earlier`.
- `failed`: the list cannot be read, or the home folder is not there.

## When something is asked

The service opens the password window, and the answer comes after it. Close the connection to take the question away.

| Answer | Meaning |
| :--- | :--- |
| `no` | The person said no, or nothing for 60 seconds |
| `away` | The person of this account is not at the screen |
| `unknown` | There is no such passkey, or nothing of an earlier account |
| `busy` | Another question is on the screen |
| `failed` | Something broke, and the journal says what |

## When an account is removed

Send `forget NUMBER` as root after the account is gone. The service also looks at `/etc/passwd` when that file changes, and erases the list of a number that is no longer in it. It erases nothing when the file is cut short or does not name root.

## When there is no socket

Without `/dev/tpmrm0` the computer has no TPM 2.0, and the service does not start. With it, the service is not running.
