//! 中继一侧的状态：哪个房间端口归哪台开服机器，哪个玩家地址是几号会话。
use crate::wire::{decode, encode, Message, Refusal};
use aws_lc_rs::{digest, hmac, rand};
use std::{collections::HashMap, net::SocketAddr};

/// 控制套接字的编号；房间套接字编号从 1 到 [`RelayConfig::rooms`]。
pub const CONTROL: usize = 0;
/// 开服机器多久不登记就收回房间。
const ROOM_IDLE_MS: u64 = 30_000;
/// 有来有往的会话多久没有数据就回收。
const SESSION_IDLE_MS: u64 = 90_000;
/// 开服机器从没回过话的会话多久回收，免得伪造来源占满名额。
const UNANSWERED_MS: u64 = 10_000;

/// 中继的设置。
#[derive(Clone, Debug)]
pub struct RelayConfig {
    /// 房间数。
    pub rooms: usize,
    /// 第一个房间端口，之后连续。
    pub base_port: u16,
    /// 开服口令；空串表示谁都能开房间。
    pub key: Vec<u8>,
    /// 每个房间的玩家地址数上限。
    pub sessions: usize,
    /// 每个房间每秒最多转发的字节数（两个方向合计）。
    pub bytes_per_second: u64,
}

impl Default for RelayConfig {
    fn default() -> Self {
        Self {
            rooms: 16,
            base_port: 40_000,
            key: Vec::new(),
            sessions: 32,
            bytes_per_second: 5_000_000,
        }
    }
}

/// 要发出的一个数据报。
#[derive(Debug)]
pub struct Outbound {
    /// 从哪个套接字发：[`CONTROL`] 或房间编号。
    pub socket: usize,
    /// 发给谁。
    pub to: SocketAddr,
    /// 内容。
    pub data: Vec<u8>,
}

struct Room {
    id: [u8; 16],
    host: SocketAddr,
    seen: u64,
    window: u64,
    used: u64,
}

struct Session {
    room: usize,
    client: SocketAddr,
    seen: u64,
    answered: bool,
}

/// 中继状态机。
pub struct Relay {
    config: RelayConfig,
    secret: hmac::Key,
    rooms: Vec<Option<Room>>,
    sessions: HashMap<u32, Session>,
    by_client: HashMap<(usize, SocketAddr), u32>,
    next: u32,
}

impl Relay {
    /// 按设置建立。
    pub fn new(config: RelayConfig) -> Result<Self, &'static str> {
        if config.rooms == 0 || usize::from(u16::MAX - config.base_port) < config.rooms - 1 {
            return Err("房间数和起始端口超出范围");
        }
        let mut seed = [0; 32];
        rand::fill(&mut seed).map_err(|_| "取不到随机数")?;
        Ok(Self {
            secret: hmac::Key::new(hmac::HMAC_SHA256, &seed),
            rooms: (0..config.rooms).map(|_| None).collect(),
            sessions: HashMap::new(),
            by_client: HashMap::new(),
            next: 0,
            config,
        })
    }

    fn cookie(&self, from: SocketAddr) -> [u8; 16] {
        let tag = hmac::sign(&self.secret, from.to_string().as_bytes());
        let mut out = [0; 16];
        out.copy_from_slice(&tag.as_ref()[..16]);
        out
    }

    fn key_ok(&self, cookie: &[u8; 16], room: &[u8; 16], mac: &[u8; 32]) -> bool {
        if self.config.key.is_empty() {
            return true;
        }
        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.config.key);
        hmac::verify(&key, &[cookie.as_slice(), room].concat(), mac).is_ok()
    }

    /// 同一房间标识优先分到同一端口，重启后玩家填的地址不变。
    fn slot(&self, id: &[u8; 16]) -> Option<usize> {
        let held = |r: &Option<Room>| r.as_ref().is_some_and(|r| r.id == *id);
        if let Some(i) = self.rooms.iter().position(held) {
            return Some(i);
        }
        let hash = digest::digest(&digest::SHA256, id);
        let start = usize::from(u16::from_le_bytes([hash.as_ref()[0], hash.as_ref()[1]]));
        (0..self.rooms.len())
            .map(|k| (start + k) % self.rooms.len())
            .find(|&i| self.rooms[i].is_none())
    }

    fn drop_room(&mut self, room: usize) {
        self.sessions.retain(|_, s| s.room != room);
        self.by_client.retain(|(r, _), _| *r != room);
    }

    /// 回收过期的房间和会话。调用方每秒调一次即可。
    pub fn expire(&mut self, now: u64) {
        for i in 0..self.rooms.len() {
            let old = |r: &Room| now.saturating_sub(r.seen) > ROOM_IDLE_MS;
            if self.rooms[i].as_ref().is_some_and(old) {
                self.rooms[i] = None;
                self.drop_room(i);
            }
        }
        self.sessions.retain(|_, s| {
            let idle = if s.answered {
                SESSION_IDLE_MS
            } else {
                UNANSWERED_MS
            };
            now.saturating_sub(s.seen) <= idle
        });
        let live = &self.sessions;
        self.by_client.retain(|_, id| live.contains_key(id));
    }

    fn within_rate(&mut self, room: usize, len: usize, now: u64) -> bool {
        let cap = self.config.bytes_per_second;
        let Some(room) = self.rooms[room].as_mut() else {
            return false;
        };
        if now.saturating_sub(room.window) >= 1000 {
            (room.window, room.used) = (now, 0);
        }
        room.used += len as u64;
        room.used <= cap
    }

    /// 处理 `socket` 上从 `from` 收到的数据报。
    pub fn receive(
        &mut self,
        socket: usize,
        from: SocketAddr,
        data: &[u8],
        now: u64,
    ) -> Option<Outbound> {
        if socket == CONTROL {
            self.host_packet(from, data, now)
        } else if socket <= self.rooms.len() {
            self.client_packet(socket - 1, from, data, now)
        } else {
            None
        }
    }

    fn client_packet(
        &mut self,
        room: usize,
        from: SocketAddr,
        data: &[u8],
        now: u64,
    ) -> Option<Outbound> {
        let host = self.rooms[room].as_ref()?.host;
        if !self.within_rate(room, data.len(), now) {
            return None;
        }
        let session = match self.by_client.get(&(room, from)) {
            Some(&id) => id,
            None => {
                let held = self.sessions.values().filter(|s| s.room == room).count();
                if held >= self.config.sessions {
                    return None;
                }
                self.next = self.next.wrapping_add(1);
                self.by_client.insert((room, from), self.next);
                self.next
            }
        };
        let entry = self.sessions.entry(session).or_insert(Session {
            room,
            client: from,
            seen: now,
            answered: false,
        });
        entry.seen = now;
        Some(Outbound {
            socket: CONTROL,
            to: host,
            data: encode(&Message::Data {
                session,
                payload: data,
            }),
        })
    }

    fn host_packet(&mut self, from: SocketAddr, data: &[u8], now: u64) -> Option<Outbound> {
        let reply = |message: Message<'_>| Outbound {
            socket: CONTROL,
            to: from,
            data: encode(&message),
        };
        match decode(data)? {
            Message::Hello => Some(reply(Message::Challenge {
                cookie: self.cookie(from),
            })),
            Message::Register { cookie, room, mac } => {
                if cookie != self.cookie(from) {
                    return Some(reply(Message::Refused(Refusal::Cookie)));
                }
                if !self.key_ok(&cookie, &room, &mac) {
                    return Some(reply(Message::Refused(Refusal::Key)));
                }
                let Some(i) = self.slot(&room) else {
                    return Some(reply(Message::Refused(Refusal::Full)));
                };
                match self.rooms[i].as_mut() {
                    Some(held) => (held.host, held.seen) = (from, now),
                    None => {
                        self.rooms[i] = Some(Room {
                            id: room,
                            host: from,
                            seen: now,
                            window: now,
                            used: 0,
                        })
                    }
                }
                let port = self.config.base_port + i as u16;
                Some(reply(Message::Registered { port }))
            }
            Message::Data { session, payload } => {
                let entry = self.sessions.get_mut(&session)?;
                let (room, client) = (entry.room, entry.client);
                if self.rooms[room].as_ref()?.host != from {
                    return None;
                }
                (entry.seen, entry.answered) = (now, true);
                if !self.within_rate(room, payload.len(), now) {
                    return None;
                }
                Some(Outbound {
                    socket: room + 1,
                    to: client,
                    data: payload.to_vec(),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
