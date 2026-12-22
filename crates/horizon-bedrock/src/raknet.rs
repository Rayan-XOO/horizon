//! A RakNet server, as far as Bedrock clients use it: the offline handshake (pings and the two
//! open-connection requests), datagrams with ACK and NACK, reliable, ordered and split frames,
//! and the connected handshake. Bedrock sends its game data as user messages starting `0xfe`, all
//! reliable-ordered on channel 0, which is what [`RakServer::send`] uses.
//!
//! Reference: CloudburstMC/Network (Apache 2.0), the RakNet transport Geyser runs on.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use crate::io::{Reader, Res, Short, Writer};

/// The bytes every offline RakNet message carries after its id.
pub const MAGIC: [u8; 16] = [
    0x00, 0xff, 0xff, 0x00, 0xfe, 0xfe, 0xfe, 0xfe, 0xfd, 0xfd, 0xfd, 0xfd, 0x12, 0x34, 0x56, 0x78,
];
/// The RakNet protocol version Mojang's client speaks.
pub const PROTOCOL: u8 = 11;

const ID_CONNECTED_PING: u8 = 0x00;
const ID_UNCONNECTED_PING: u8 = 0x01;
const ID_UNCONNECTED_PING_OPEN: u8 = 0x02;
const ID_CONNECTED_PONG: u8 = 0x03;
const ID_OPEN_REQUEST_1: u8 = 0x05;
const ID_OPEN_REPLY_1: u8 = 0x06;
const ID_OPEN_REQUEST_2: u8 = 0x07;
const ID_OPEN_REPLY_2: u8 = 0x08;
const ID_CONNECTION_REQUEST: u8 = 0x09;
const ID_CONNECTION_ACCEPTED: u8 = 0x10;
const ID_ALREADY_CONNECTED: u8 = 0x12;
const ID_NEW_INCOMING: u8 = 0x13;
const ID_DISCONNECT: u8 = 0x15;
const ID_INCOMPATIBLE: u8 = 0x19;
const ID_UNCONNECTED_PONG: u8 = 0x1c;

/// `HORIZON_BEDROCK_TRACE=1` logs RakNet's handshake to stderr.
fn trace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("HORIZON_BEDROCK_TRACE").is_some())
}

const FLAG_VALID: u8 = 0x80;
const FLAG_ACK: u8 = 0x40;
const FLAG_NACK: u8 = 0x20;
const FLAG_SPLIT: u8 = 0x10;

const MIN_MTU: usize = 576;
const MAX_MTU: usize = 1400;
/// IP and UDP headers, which RakNet counts in its MTU.
const IP_UDP: usize = 28;
/// A frame header at its largest: flags, length, message, sequence and order indexes, split.
const MAX_FRAME_HEADER: usize = 1 + 2 + 3 + 3 + 4 + 10;
const MAX_SPLIT_COUNT: u32 = 8192;
const MAX_SPLITS_IN_FLIGHT: usize = 64;
const TIMEOUT: Duration = Duration::from_secs(10);
const RESEND_AFTER: Duration = Duration::from_millis(400);
const MAX_SESSIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reliability {
    Unreliable = 0,
    UnreliableSequenced = 1,
    Reliable = 2,
    ReliableOrdered = 3,
    ReliableSequenced = 4,
}

fn is_reliable(r: u8) -> bool {
    matches!(r, 2 | 3 | 4 | 6 | 7)
}

fn is_ordered(r: u8) -> bool {
    matches!(r, 3 | 7)
}

fn is_sequenced(r: u8) -> bool {
    matches!(r, 1 | 4)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) reliability: u8,
    pub(crate) message_index: u32,
    pub(crate) sequence_index: u32,
    pub(crate) order_index: u32,
    pub(crate) channel: u8,
    pub(crate) split: Option<(u32, u16, u32)>,
    pub(crate) body: Vec<u8>,
}

impl Frame {
    pub(crate) fn write(&self, w: &mut Writer) {
        let split = if self.split.is_some() { FLAG_SPLIT } else { 0 };
        w.u8(self.reliability << 5 | split);
        w.u16_be((self.body.len() * 8) as u16);
        if is_reliable(self.reliability) {
            w.u24_le(self.message_index);
        }
        if is_sequenced(self.reliability) {
            w.u24_le(self.sequence_index);
        }
        if is_ordered(self.reliability) || is_sequenced(self.reliability) {
            w.u24_le(self.order_index).u8(self.channel);
        }
        if let Some((count, id, index)) = self.split {
            w.u32_be(count).u16_be(id).u32_be(index);
        }
        w.bytes(&self.body);
    }

    pub(crate) fn read(r: &mut Reader) -> Res<Self> {
        let flags = r.u8()?;
        let reliability = flags >> 5;
        let bits = r.u16_be()? as usize;
        let mut f = Frame {
            reliability,
            message_index: 0,
            sequence_index: 0,
            order_index: 0,
            channel: 0,
            split: None,
            body: Vec::new(),
        };
        if is_reliable(reliability) {
            f.message_index = r.u24_le()?;
        }
        if is_sequenced(reliability) {
            f.sequence_index = r.u24_le()?;
        }
        if is_ordered(reliability) || is_sequenced(reliability) {
            f.order_index = r.u24_le()?;
            f.channel = r.u8()?;
            if f.channel >= 16 {
                return Err(Short("order channel"));
            }
        }
        if flags & FLAG_SPLIT != 0 {
            f.split = Some((r.u32_be()?, r.u16_be()?, r.u32_be()?));
        }
        f.body = r.bytes(bits.div_ceil(8))?.to_vec();
        Ok(f)
    }

    fn size(&self) -> usize {
        let mut n = 3 + self.body.len();
        if is_reliable(self.reliability) {
            n += 3;
        }
        if is_sequenced(self.reliability) {
            n += 3;
        }
        if is_ordered(self.reliability) || is_sequenced(self.reliability) {
            n += 4;
        }
        if self.split.is_some() {
            n += 10;
        }
        n
    }
}

pub(crate) fn write_address(w: &mut Writer, a: SocketAddr) {
    match a.ip() {
        IpAddr::V4(ip) => {
            w.u8(4);
            for b in ip.octets() {
                w.u8(!b);
            }
            w.u16_be(a.port());
        }
        IpAddr::V6(ip) => {
            w.u8(6).u16_le(23).u16_be(a.port()).u32_be(0).bytes(&ip.octets()).u32_be(0);
        }
    }
}

fn read_address(r: &mut Reader) -> Res<()> {
    match r.u8()? {
        4 => r.skip(6),
        6 => r.skip(28),
        _ => Err(Short("address family")),
    }
}

/// Sequence numbers as ACK/NACK records: runs become ranges.
fn write_records(w: &mut Writer, seqs: &mut Vec<u32>) {
    seqs.sort_unstable();
    seqs.dedup();
    let mut records: Vec<(u32, u32)> = Vec::new();
    for &s in seqs.iter() {
        match records.last_mut() {
            Some((_, end)) if *end + 1 == s => *end = s,
            _ => records.push((s, s)),
        }
    }
    w.u16_be(records.len() as u16);
    for (start, end) in records {
        if start == end {
            w.u8(1).u24_le(start);
        } else {
            w.u8(0).u24_le(start).u24_le(end);
        }
    }
}

pub(crate) fn read_records(r: &mut Reader) -> Res<Vec<u32>> {
    let n = r.u16_be()?;
    let mut out = Vec::new();
    for _ in 0..n {
        if r.bool()? {
            out.push(r.u24_le()?);
        } else {
            let (start, end) = (r.u24_le()?, r.u24_le()?);
            if end < start || end - start > 4096 {
                return Err(Short("ack range"));
            }
            out.extend(start..=end);
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RakEvent {
    /// The connected handshake finished: messages may flow.
    Connected(SocketAddr),
    /// A user message (Bedrock's start with `0xfe`).
    Message(SocketAddr, Vec<u8>),
    Disconnected(SocketAddr),
}

struct Split {
    parts: Vec<Option<Vec<u8>>>,
    have: u32,
}

struct Session {
    mtu: usize,
    connected: bool,
    last_heard: Instant,
    // receiving
    highest_seq: Option<u32>,
    acks: Vec<u32>,
    nacks: Vec<u32>,
    reliable_base: u32,
    reliable_seen: HashSet<u32>,
    order_expected: [u32; 16],
    order_held: [BTreeMap<u32, Vec<u8>>; 16],
    splits: HashMap<u16, Split>,
    // sending
    next_seq: u32,
    next_message: u32,
    next_order: [u32; 16],
    next_split: u16,
    queue: VecDeque<Frame>,
    in_flight: BTreeMap<u32, (Instant, Vec<Frame>)>,
}

impl Session {
    fn new(mtu: usize, now: Instant) -> Self {
        Self {
            mtu,
            connected: false,
            last_heard: now,
            highest_seq: None,
            acks: Vec::new(),
            nacks: Vec::new(),
            reliable_base: 0,
            reliable_seen: HashSet::new(),
            order_expected: [0; 16],
            order_held: Default::default(),
            splits: HashMap::new(),
            next_seq: 0,
            next_message: 0,
            next_order: [0; 16],
            next_split: 0,
            queue: VecDeque::new(),
            in_flight: BTreeMap::new(),
        }
    }

    fn frame_room(&self) -> usize {
        self.mtu - IP_UDP - 4 - MAX_FRAME_HEADER
    }

    fn enqueue(&mut self, body: &[u8], reliability: Reliability, channel: u8) {
        let r = reliability as u8;
        let order_index = if is_ordered(r) || is_sequenced(r) {
            let i = self.next_order[channel as usize];
            self.next_order[channel as usize] += 1;
            i
        } else {
            0
        };
        let room = self.frame_room();
        let chunks: Vec<&[u8]> = if body.is_empty() { vec![body] } else { body.chunks(room).collect() };
        // A split message must be reliable: its parts are reassembled by message.
        let r = if chunks.len() > 1 && !is_reliable(r) { Reliability::Reliable as u8 } else { r };
        let split_id = self.next_split;
        if chunks.len() > 1 {
            self.next_split = self.next_split.wrapping_add(1);
        }
        let count = chunks.len() as u32;
        for (i, chunk) in chunks.into_iter().enumerate() {
            let message_index = if is_reliable(r) {
                let m = self.next_message;
                self.next_message += 1;
                m
            } else {
                0
            };
            self.queue.push_back(Frame {
                reliability: r,
                message_index,
                sequence_index: 0,
                order_index,
                channel,
                split: (count > 1).then_some((count, split_id, i as u32)),
                body: chunk.to_vec(),
            });
        }
    }

    /// Takes a received datagram's sequence number; the frames it carries are new.
    fn note_seq(&mut self, seq: u32) {
        self.acks.push(seq);
        match self.highest_seq {
            Some(h) if seq <= h => {
                self.nacks.retain(|&n| n != seq);
            }
            Some(h) => {
                for missing in h + 1..seq {
                    if self.nacks.len() < 512 {
                        self.nacks.push(missing);
                    }
                }
                self.highest_seq = Some(seq);
            }
            None => {
                for missing in 0..seq.min(512) {
                    self.nacks.push(missing);
                }
                self.highest_seq = Some(seq);
            }
        }
    }

    /// `false` for a reliable frame already taken.
    fn first_time(&mut self, f: &Frame) -> bool {
        if !is_reliable(f.reliability) {
            return true;
        }
        if f.message_index < self.reliable_base || !self.reliable_seen.insert(f.message_index) {
            return false;
        }
        while self.reliable_seen.remove(&self.reliable_base) {
            self.reliable_base += 1;
        }
        true
    }

    /// A whole message out of a frame, once its split parts are all in.
    fn assemble(&mut self, f: Frame) -> Option<Frame> {
        let Some((count, id, index)) = f.split else { return Some(f) };
        if count == 0 || count > MAX_SPLIT_COUNT || index >= count {
            return None;
        }
        if !self.splits.contains_key(&id) && self.splits.len() >= MAX_SPLITS_IN_FLIGHT {
            return None;
        }
        let s = self.splits.entry(id).or_insert_with(|| Split { parts: vec![None; count as usize], have: 0 });
        if s.parts.len() != count as usize {
            return None;
        }
        if s.parts[index as usize].is_none() {
            s.parts[index as usize] = Some(f.body.clone());
            s.have += 1;
        }
        if s.have < count {
            return None;
        }
        let s = self.splits.remove(&id)?;
        let body = s.parts.into_iter().flatten().flatten().collect();
        Some(Frame { split: None, body, ..f })
    }

    /// Messages in their order: ordered ones wait for those before them on their channel.
    fn release(&mut self, f: Frame, out: &mut Vec<Vec<u8>>) {
        if !is_ordered(f.reliability) {
            if is_sequenced(f.reliability) && f.order_index < self.order_expected[f.channel as usize] {
                return;
            }
            out.push(f.body);
            return;
        }
        let ch = f.channel as usize;
        if f.order_index < self.order_expected[ch] {
            return;
        }
        if self.order_held[ch].len() < 4096 {
            self.order_held[ch].insert(f.order_index, f.body);
        }
        while let Some(body) = self.order_held[ch].remove(&self.order_expected[ch]) {
            self.order_expected[ch] += 1;
            out.push(body);
        }
    }
}

pub struct RakServer {
    sock: UdpSocket,
    guid: u64,
    advertisement: Vec<u8>,
    sessions: HashMap<SocketAddr, Session>,
    started: Instant,
}

impl RakServer {
    pub fn bind(addr: SocketAddr, guid: u64) -> io::Result<Self> {
        let sock = UdpSocket::bind(addr)?;
        sock.set_nonblocking(true)?;
        let _ = sock.set_broadcast(true);
        Ok(Self { sock, guid, advertisement: Vec::new(), sessions: HashMap::new(), started: Instant::now() })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.sock.local_addr()
    }

    pub fn guid(&self) -> u64 {
        self.guid
    }

    /// What the server list shows: Bedrock's `MCPE;...;` line ([`crate::proto::advertisement`]).
    pub fn set_advertisement(&mut self, text: &str) {
        self.advertisement = text.as_bytes().to_vec();
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    fn millis(&self) -> i64 {
        self.started.elapsed().as_millis() as i64
    }

    fn reply(&self, to: SocketAddr, w: &Writer) {
        let _ = self.sock.send_to(&w.buf, to);
    }

    /// Queues a message for `to`, reliable and ordered on channel 0.
    pub fn send(&mut self, to: SocketAddr, body: &[u8]) {
        if let Some(s) = self.sessions.get_mut(&to) {
            s.enqueue(body, Reliability::ReliableOrdered, 0);
        }
    }

    /// Tells the client goodbye and forgets it.
    pub fn disconnect(&mut self, to: SocketAddr) {
        if let Some(mut s) = self.sessions.remove(&to) {
            s.enqueue(&[ID_DISCONNECT], Reliability::Unreliable, 0);
            self.flush(to, &mut s, Instant::now());
        }
    }

    /// Reads every datagram waiting, then sends what is due: ACKs, NACKs, queued and lost frames.
    pub fn poll(&mut self, now: Instant, events: &mut Vec<RakEvent>) {
        let mut buf = [0u8; 2048];
        loop {
            match self.sock.recv_from(&mut buf) {
                Ok((n, from)) => {
                    let _ = self.datagram(&buf[..n], from, now, events);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => continue,
                Err(_) => break,
            }
        }
        let addrs: Vec<SocketAddr> = self.sessions.keys().copied().collect();
        for addr in addrs {
            let mut s = self.sessions.remove(&addr).unwrap();
            if now.duration_since(s.last_heard) > TIMEOUT {
                if s.connected {
                    events.push(RakEvent::Disconnected(addr));
                }
                continue;
            }
            self.flush(addr, &mut s, now);
            self.sessions.insert(addr, s);
        }
    }

    fn flush(&self, addr: SocketAddr, s: &mut Session, now: Instant) {
        if !s.acks.is_empty() {
            let mut w = Writer::with(FLAG_VALID | FLAG_ACK);
            write_records(&mut w, &mut s.acks);
            self.reply(addr, &w);
            s.acks.clear();
        }
        if !s.nacks.is_empty() {
            let mut w = Writer::with(FLAG_VALID | FLAG_NACK);
            write_records(&mut w, &mut s.nacks);
            self.reply(addr, &w);
            s.nacks.clear();
        }
        // Lost frames go back in the queue under a new datagram.
        let late: Vec<u32> =
            s.in_flight.iter().filter(|(_, (t, _))| now.duration_since(*t) >= RESEND_AFTER).map(|(k, _)| *k).collect();
        for seq in late.into_iter().rev() {
            if let Some((_, frames)) = s.in_flight.remove(&seq) {
                for f in frames.into_iter().rev() {
                    s.queue.push_front(f);
                }
            }
        }
        let room = s.mtu - IP_UDP - 4;
        while !s.queue.is_empty() {
            let mut frames = Vec::new();
            let mut size = 0;
            while let Some(f) = s.queue.front() {
                if !frames.is_empty() && size + f.size() > room {
                    break;
                }
                size += f.size();
                frames.push(s.queue.pop_front().unwrap());
            }
            let seq = s.next_seq;
            s.next_seq = (s.next_seq + 1) & 0xff_ffff;
            let mut w = Writer::with(FLAG_VALID | 0x04);
            w.u24_le(seq);
            for f in &frames {
                f.write(&mut w);
            }
            self.reply(addr, &w);
            let reliable: Vec<Frame> = frames.into_iter().filter(|f| is_reliable(f.reliability)).collect();
            if !reliable.is_empty() {
                s.in_flight.insert(seq, (now, reliable));
            }
        }
    }

    fn datagram(&mut self, d: &[u8], from: SocketAddr, now: Instant, events: &mut Vec<RakEvent>) -> Res<()> {
        let Some(&id) = d.first() else { return Ok(()) };
        if trace() && (id & FLAG_VALID == 0 || !self.sessions.contains_key(&from)) {
            log::warn!("[raknet] {from} offline 0x{id:02x} len {}", d.len());
        }
        if id & FLAG_VALID != 0 && self.sessions.contains_key(&from) {
            return self.online(d, from, now, events);
        }
        let mut r = Reader::new(&d[1..]);
        match id {
            ID_UNCONNECTED_PING | ID_UNCONNECTED_PING_OPEN => {
                let time = r.i64_be()?;
                if r.bytes(16)? != MAGIC {
                    return Ok(());
                }
                let mut w = Writer::with(ID_UNCONNECTED_PONG);
                w.i64_be(time).i64_be(self.guid as i64).bytes(&MAGIC);
                w.u16_be(self.advertisement.len() as u16).bytes(&self.advertisement);
                self.reply(from, &w);
            }
            ID_OPEN_REQUEST_1 => {
                if r.bytes(16)? != MAGIC {
                    return Ok(());
                }
                let protocol = r.u8()?;
                if protocol != PROTOCOL {
                    let mut w = Writer::with(ID_INCOMPATIBLE);
                    w.u8(PROTOCOL).bytes(&MAGIC).i64_be(self.guid as i64);
                    self.reply(from, &w);
                    return Ok(());
                }
                let mtu = (d.len() + IP_UDP).clamp(MIN_MTU, MAX_MTU);
                let mut w = Writer::with(ID_OPEN_REPLY_1);
                w.bytes(&MAGIC).i64_be(self.guid as i64).bool(false).u16_be(mtu as u16);
                self.reply(from, &w);
            }
            ID_OPEN_REQUEST_2 => {
                if r.bytes(16)? != MAGIC {
                    return Ok(());
                }
                read_address(&mut r)?;
                let mtu = r.u16_be()? as usize;
                let _client_guid = r.i64_be()?;
                if !(MIN_MTU..=MAX_MTU).contains(&mtu)
                    || self.sessions.contains_key(&from)
                    || self.sessions.len() >= MAX_SESSIONS
                {
                    let mut w = Writer::with(ID_ALREADY_CONNECTED);
                    w.bytes(&MAGIC).i64_be(self.guid as i64);
                    self.reply(from, &w);
                    return Ok(());
                }
                let mut w = Writer::with(ID_OPEN_REPLY_2);
                w.bytes(&MAGIC).i64_be(self.guid as i64);
                write_address(&mut w, from);
                w.u16_be(mtu as u16).bool(false);
                self.reply(from, &w);
                self.sessions.insert(from, Session::new(mtu, now));
            }
            _ => {}
        }
        Ok(())
    }

    fn online(&mut self, d: &[u8], from: SocketAddr, now: Instant, events: &mut Vec<RakEvent>) -> Res<()> {
        let mut s = self.sessions.remove(&from).unwrap();
        s.last_heard = now;
        let result = self.online_in(&mut s, d, from, now, events);
        if s.mtu > 0 {
            self.sessions.insert(from, s);
        }
        result
    }

    fn online_in(&mut self, s: &mut Session, d: &[u8], from: SocketAddr, now: Instant, events: &mut Vec<RakEvent>) -> Res<()> {
        let id = d[0];
        let mut r = Reader::new(&d[1..]);
        if id & FLAG_ACK != 0 {
            for seq in read_records(&mut r)? {
                s.in_flight.remove(&seq);
            }
            return Ok(());
        }
        if id & FLAG_NACK != 0 {
            for seq in read_records(&mut r)? {
                if let Some((_, frames)) = s.in_flight.remove(&seq) {
                    for f in frames.into_iter().rev() {
                        s.queue.push_front(f);
                    }
                }
            }
            return Ok(());
        }
        let seq = r.u24_le()?;
        s.note_seq(seq);
        let mut messages = Vec::new();
        while r.remaining() > 0 {
            let f = Frame::read(&mut r)?;
            if !s.first_time(&f) {
                continue;
            }
            if let Some(f) = s.assemble(f) {
                s.release(f, &mut messages);
            }
        }
        for m in messages {
            let Some(&mid) = m.first() else { continue };
            let mut mr = Reader::new(&m[1..]);
            match mid {
                ID_CONNECTED_PING => {
                    let t = mr.i64_be()?;
                    let mut w = Writer::with(ID_CONNECTED_PONG);
                    w.i64_be(t).i64_be(self.millis());
                    s.enqueue(&w.buf, Reliability::Unreliable, 0);
                }
                ID_CONNECTED_PONG => {}
                ID_CONNECTION_REQUEST => {
                    let _guid = mr.i64_be()?;
                    let time = mr.i64_be()?;
                    let mut w = Writer::with(ID_CONNECTION_ACCEPTED);
                    write_address(&mut w, from);
                    w.u16_be(0);
                    let local: SocketAddr = if from.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }.parse().unwrap();
                    let loopback: SocketAddr = if from.is_ipv4() { "127.0.0.1:0" } else { "[::1]:0" }.parse().unwrap();
                    write_address(&mut w, loopback);
                    for _ in 1..10 {
                        write_address(&mut w, local);
                    }
                    w.i64_be(time).i64_be(self.millis());
                    s.enqueue(&w.buf, Reliability::Reliable, 0);
                }
                ID_NEW_INCOMING => {
                    if trace() {
                        log::warn!("[raknet] {from} connected");
                    }
                    if !s.connected {
                        s.connected = true;
                        events.push(RakEvent::Connected(from));
                    }
                }
                ID_DISCONNECT => {
                    if s.connected {
                        events.push(RakEvent::Disconnected(from));
                    }
                    s.mtu = 0;
                    return Ok(());
                }
                0x80..=0xff if s.connected => events.push(RakEvent::Message(from, m)),
                _ => {}
            }
        }
        self.flush(from, s, now);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let f = Frame {
            reliability: 3,
            message_index: 7,
            sequence_index: 0,
            order_index: 9,
            channel: 0,
            split: Some((3, 1, 2)),
            body: vec![1, 2, 3],
        };
        let mut w = Writer::new();
        f.write(&mut w);
        assert_eq!(w.buf.len(), f.size());
        assert_eq!(Frame::read(&mut Reader::new(&w.buf)), Ok(f));
    }

    #[test]
    fn ack_records_make_ranges() {
        let mut w = Writer::new();
        write_records(&mut w, &mut vec![5, 1, 2, 3, 9]);
        let mut back = read_records(&mut Reader::new(&w.buf)).unwrap();
        back.sort();
        assert_eq!(back, vec![1, 2, 3, 5, 9]);
        assert_eq!(&w.buf[..2], &[0, 3]);
    }

    #[test]
    fn ordered_messages_wait_for_the_gap() {
        let mut s = Session::new(1400, Instant::now());
        let f = |i: u32, m: u32| Frame {
            reliability: 3,
            message_index: m,
            sequence_index: 0,
            order_index: i,
            channel: 0,
            split: None,
            body: vec![i as u8],
        };
        let mut out = Vec::new();
        s.release(f(1, 1), &mut out);
        assert!(out.is_empty());
        s.release(f(0, 0), &mut out);
        assert_eq!(out, vec![vec![0], vec![1]]);
    }

    #[test]
    fn duplicates_are_dropped() {
        let mut s = Session::new(1400, Instant::now());
        let f = Frame { reliability: 2, message_index: 0, sequence_index: 0, order_index: 0, channel: 0, split: None, body: vec![] };
        assert!(s.first_time(&f));
        assert!(!s.first_time(&f));
    }

    #[test]
    fn big_messages_split_and_join() {
        let mut tx = Session::new(576, Instant::now());
        let body: Vec<u8> = (0..5000u32).map(|i| i as u8).collect();
        tx.enqueue(&body, Reliability::ReliableOrdered, 0);
        assert!(tx.queue.len() > 1);
        let mut rx = Session::new(576, Instant::now());
        let mut out = Vec::new();
        for f in tx.queue.drain(..).rev() {
            if let Some(f) = rx.assemble(f) {
                rx.release(f, &mut out);
            }
        }
        assert_eq!(out, vec![body]);
    }

    #[test]
    fn missing_sequence_numbers_are_nacked() {
        let mut s = Session::new(1400, Instant::now());
        s.note_seq(0);
        s.note_seq(3);
        assert_eq!(s.nacks, vec![1, 2]);
        s.note_seq(1);
        assert_eq!(s.nacks, vec![2]);
    }
}
