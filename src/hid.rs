// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How messages travel to a security key over USB: in packets of 64 bytes,
//! on a channel for each program that talks.
//!
//! [`Link`] takes packets and answers with packets. It opens nothing and
//! knows no time; the service tells it when a message has stopped halfway.

/// One packet.
pub type Packet = [u8; 64];

/// The longest message that fits into packets.
pub const LONGEST: usize = FIRST + 128 * NEXT;

const FIRST: usize = 64 - 7;
const NEXT: usize = 64 - 5;

const EVERYONE: u32 = 0xFFFF_FFFF;

const PING: u8 = 0x01;
const INIT: u8 = 0x06;
const CBOR: u8 = 0x10;
const CANCEL: u8 = 0x11;
const KEEPALIVE: u8 = 0x3B;
const ERROR: u8 = 0x3F;

const INVALID_COMMAND: u8 = 0x01;
const INVALID_LENGTH: u8 = 0x03;
const INVALID_SEQUENCE: u8 = 0x04;
const TIMEOUT: u8 = 0x05;
const BUSY: u8 = 0x06;
const INVALID_CHANNEL: u8 = 0x0B;
const OTHER: u8 = 0x7F;

/// Version 2 of the protocol, version 0.0.1 of this device, CBOR yes, the
/// old U2F messages no.
const ABOUT: [u8; 5] = [2, 0, 0, 1, 0x04 | 0x08];

/// What the service must do after a packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// Answer this message, with [`Link::answer`] and the same `number`.
    Begin {
        /// Which request this is.
        number: u64,
        /// The channel of the program that sent it.
        channel: u32,
        /// The message.
        message: Vec<u8>,
    },
    /// Stop asking the person, and answer this request with "cancelled".
    Cancel {
        /// Which request this is.
        number: u64,
    },
    /// Stop asking the person. The program does not wait for an answer.
    Forget {
        /// Which request this is.
        number: u64,
    },
}

/// Packets to send, and perhaps something to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    /// To send, in this order.
    pub packets: Vec<Packet>,
    /// To do.
    pub task: Option<Task>,
}

impl Reply {
    fn error(channel: u32, code: u8) -> Self {
        packets(channel, ERROR, &[code]).into()
    }
}

impl From<Vec<Packet>> for Reply {
    fn from(packets: Vec<Packet>) -> Self {
        let task = None;
        Self { packets, task }
    }
}

impl From<Task> for Reply {
    fn from(task: Task) -> Self {
        let (packets, task) = (Vec::new(), Some(task));
        Self { packets, task }
    }
}

/// A message of which some packets are still to come.
#[derive(Debug)]
struct Half {
    channel: u32,
    command: u8,
    count: usize,
    data: Vec<u8>,
    next: u8,
}

/// A message that the service answers now.
#[derive(Debug, Clone, Copy)]
struct Open {
    channel: u32,
    number: u64,
}

/// The state of the line between the programs and the security key.
#[derive(Debug, Default)]
pub struct Link {
    channels: u32,
    requests: u64,
    half: Option<Half>,
    open: Option<Open>,
}

impl Link {
    /// Takes one packet from a program.
    pub fn receive(&mut self, packet: &Packet) -> Reply {
        let channel = u32::from_be_bytes([packet[0], packet[1], packet[2], packet[3]]);
        if packet[4] < 0x80 {
            return self.more(channel, packet[4], &packet[5..]);
        }
        let command = packet[4] & 0x7F;
        let count = usize::from(packet[5]) << 8 | usize::from(packet[6]);
        let data = &packet[7..];
        let known = channel != 0 && channel <= self.channels;
        match command {
            INIT if known || channel == EVERYONE => self.init(channel, count, data),
            _ if !known => Reply::error(channel, INVALID_CHANNEL),
            CANCEL => self.cancel(channel),
            _ => self.first(channel, command, count, data),
        }
    }

    /// The packets of the answer to request `number`. None when the program
    /// does not wait for it any more.
    pub fn answer(&mut self, number: u64, message: &[u8]) -> Vec<Packet> {
        let Some(open) = self.open.take_if(|open| open.number == number) else {
            return Vec::new();
        };
        if message.len() > LONGEST {
            return packets(open.channel, ERROR, &[OTHER]);
        }
        packets(open.channel, CBOR, message)
    }

    /// The packet that says "still waiting for the person". It belongs on the
    /// line every 100 milliseconds while a request is open.
    #[must_use]
    pub fn waiting(&self) -> Vec<Packet> {
        let packet = |open: Open| packets(open.channel, KEEPALIVE, &[2]);
        self.open.map(packet).unwrap_or_default()
    }

    /// How much there is of a message that is still arriving.
    #[must_use]
    pub fn arrived(&self) -> usize {
        self.half.as_ref().map_or(0, |half| half.data.len())
    }

    /// Gives up a message that stopped halfway.
    pub fn expire(&mut self) -> Vec<Packet> {
        let half = self.half.take();
        let error = |half: Half| packets(half.channel, ERROR, &[TIMEOUT]);
        half.map(error).unwrap_or_default()
    }

    /// A program asks for a channel, or begins again on its own.
    fn init(&mut self, channel: u32, count: usize, data: &[u8]) -> Reply {
        if count != 8 {
            return Reply::error(channel, INVALID_LENGTH);
        }
        let mut task = None;
        let given = if channel == EVERYONE {
            // The highest number is not a channel; the count begins again.
            self.channels = self.channels % (EVERYONE - 1) + 1;
            self.channels
        } else {
            self.half.take_if(|half| half.channel == channel);
            let open = self.open.take_if(|open| open.channel == channel);
            task = open.map(|Open { number, .. }| Task::Forget { number });
            channel
        };
        let about = [&data[..8], &given.to_be_bytes(), &ABOUT].concat();
        let packets = packets(channel, INIT, &about);
        Reply { packets, task }
    }

    fn cancel(&self, channel: u32) -> Reply {
        let open = self.open.filter(|open| open.channel == channel);
        let task = open.map(|Open { number, .. }| Task::Cancel { number });
        task.map(Reply::from).unwrap_or_default()
    }

    fn first(&mut self, channel: u32, command: u8, count: usize, data: &[u8]) -> Reply {
        let same = self.half.take_if(|half| half.channel == channel);
        if same.is_some() {
            return Reply::error(channel, INVALID_SEQUENCE);
        }
        if self.half.is_some() || self.open.is_some() {
            return Reply::error(channel, BUSY);
        }
        if command != PING && command != CBOR {
            return Reply::error(channel, INVALID_COMMAND);
        }
        if count > LONGEST || (command == CBOR && count == 0) {
            return Reply::error(channel, INVALID_LENGTH);
        }
        let (data, next) = (data.to_vec(), 0);
        self.grow(Half {
            channel,
            command,
            count,
            data,
            next,
        })
    }

    fn more(&mut self, channel: u32, sequence: u8, data: &[u8]) -> Reply {
        let Some(mut half) = self.half.take_if(|half| half.channel == channel) else {
            return Reply::default();
        };
        if half.next != sequence {
            return Reply::error(channel, INVALID_SEQUENCE);
        }
        half.data.extend(data);
        half.next += 1;
        self.grow(half)
    }

    /// Waits for more packets, or hands over the whole message.
    fn grow(&mut self, mut half: Half) -> Reply {
        if half.data.len() < half.count {
            self.half = Some(half);
            return Reply::default();
        }
        half.data.truncate(half.count);
        if half.command == PING {
            return packets(half.channel, PING, &half.data).into();
        }
        self.requests += 1;
        let (channel, number) = (half.channel, self.requests);
        self.open = Some(Open { channel, number });
        let message = half.data;
        Task::Begin {
            number,
            channel,
            message,
        }
        .into()
    }
}

/// Splits `data`, of [`LONGEST`] bytes at most, into packets.
fn packets(channel: u32, command: u8, data: &[u8]) -> Vec<Packet> {
    let (first, rest) = data.split_at(data.len().min(FIRST));
    let [.., high, low] = data.len().to_be_bytes();
    let mut out = vec![packet(channel, &[command | 0x80, high, low], first)];
    for (sequence, part) in (0..0x80).zip(rest.chunks(NEXT)) {
        out.push(packet(channel, &[sequence], part));
    }
    out
}

fn packet(channel: u32, head: &[u8], data: &[u8]) -> Packet {
    let mut out = [0; 64];
    let bytes = [&channel.to_be_bytes(), head, data].concat();
    out[..bytes.len()].copy_from_slice(&bytes);
    out
}
