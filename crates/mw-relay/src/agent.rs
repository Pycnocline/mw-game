//! 开服机器一侧的状态：问好、登记、保活，以及拆出中继转来的数据。
use crate::wire::{decode, encode, Message, Refusal};
use aws_lc_rs::{hmac, rand};

/// 收到中继的消息后要做的事。
#[derive(Debug, PartialEq, Eq)]
pub enum AgentEvent {
    /// 把这个数据报发回给中继。
    Send(Vec<u8>),
    /// 登记成功，玩家连这个端口。保活时每次都会再报。
    Registered(u16),
    /// 被拒。[`Refusal::Cookie`] 会在下次 [`Agent::tick`] 自动重来。
    Refused(Refusal),
    /// 某个玩家发来的数据，应转给本机游戏服务端。
    Forward {
        /// 玩家会话号，回包时原样带上。
        session: u32,
        /// 数据内容。
        payload: Vec<u8>,
    },
}

/// 生成一个新的房间标识。
pub fn random_room(out: &mut [u8; 16]) -> Result<(), &'static str> {
    rand::fill(out).map_err(|_| "取不到随机数")
}

/// 开服端状态机。
pub struct Agent {
    room: [u8; 16],
    key: Vec<u8>,
    cookie: Option<[u8; 16]>,
}

impl Agent {
    /// `room` 由开服机器生成并保存；`key` 是中继的开服口令，没有就传空串。
    pub fn new(room: [u8; 16], key: String) -> Self {
        Self {
            room,
            key: key.into_bytes(),
            cookie: None,
        }
    }

    /// 定期（每 10 秒，未登记上时每秒）发给中继的数据报。
    pub fn tick(&self) -> Vec<u8> {
        let Some(cookie) = self.cookie else {
            return encode(&Message::Hello);
        };
        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.key);
        let tag = hmac::sign(&key, &[cookie.as_slice(), &self.room].concat());
        let mut mac = [0; 32];
        mac.copy_from_slice(tag.as_ref());
        encode(&Message::Register {
            cookie,
            room: self.room,
            mac,
        })
    }

    /// 处理一个来自中继的数据报。
    pub fn receive(&mut self, data: &[u8]) -> Option<AgentEvent> {
        Some(match decode(data)? {
            Message::Challenge { cookie } => {
                self.cookie = Some(cookie);
                AgentEvent::Send(self.tick())
            }
            Message::Registered { port } => AgentEvent::Registered(port),
            Message::Refused(why) => {
                if why == Refusal::Cookie {
                    self.cookie = None;
                }
                AgentEvent::Refused(why)
            }
            Message::Data { session, payload } => AgentEvent::Forward {
                session,
                payload: payload.to_vec(),
            },
            Message::Hello | Message::Register { .. } => return None,
        })
    }
}
