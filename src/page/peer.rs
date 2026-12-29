// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Whose program is at the other end. The standard library cannot tell yet,
//! so this file holds the one call to the system, and the only `unsafe`.
#![expect(unsafe_code, reason = "getsockopt is not in the standard library")]

use std::ffi::{c_int, c_void};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

const SOL_SOCKET: c_int = 1;
const SO_PEERCRED: c_int = 17;

/// `struct ucred` of Linux.
#[repr(C)]
struct Peer {
    process: i32,
    owner: u32,
    group: u32,
}

extern "C" {
    fn getsockopt(
        socket: c_int,
        level: c_int,
        name: c_int,
        value: *mut c_void,
        length: *mut u32,
    ) -> c_int;
}

/// The number that no account has.
pub const NOBODY: u32 = u32::MAX;

/// The number of the account whose program opened the connection. Linux noted
/// it at that moment, and the program cannot choose it. [`NOBODY`] when this
/// is not a socket.
#[must_use]
pub fn owner(stream: &UnixStream) -> u32 {
    let (process, owner, group) = (0, NOBODY, NOBODY);
    let mut peer = Peer {
        process,
        owner,
        group,
    };
    let mut length = size_of::<Peer>() as u32;
    let value = (&raw mut peer).cast();
    // SAFETY: the socket is open while `stream` lives. `value` points to a
    // `Peer` that nothing else uses now, `length` is its size, and every
    // twelve bytes are a right `Peer`.
    let answer = unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_SOCKET,
            SO_PEERCRED,
            value,
            &raw mut length,
        )
    };
    if answer == 0 {
        peer.owner
    } else {
        NOBODY
    }
}
