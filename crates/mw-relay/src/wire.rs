//! 开服机器与中继之间的数据报格式：`MWR1`、一个类型字节、定长字段。

const MAGIC: &[u8; 4] = b"MWR1";
/// Hello 要垫到这么长，保证中继的回复不比请求大。
const HELLO_LEN: usize = 32;
/// 转发数据时在原数据报前面多出的字节数。
pub const DATA_OVERHEAD: usize = 9;

/// 中继拒绝登记的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 回执值不对，多半是中继重启过；重新 Hello 即可。
    Cookie,
    /// 中继设了口令，而这边没给对。
    Key,
    /// 房间端口用完了。
    Full,
}

/// 一条控制或转发消息。
#[derive(Debug, PartialEq, Eq)]
pub enum Message<'a> {
    /// 开服机器问好。
    Hello,
    /// 中继给出与来源地址绑定的回执值，防伪造来源。
    Challenge {
        /// 下次 Register 原样带回。
        cookie: [u8; 16],
    },
    /// 登记房间；登记后定期重发当保活。
    Register {
        /// 来自 Challenge。
        cookie: [u8; 16],
        /// 开服机器自己生成并保存的房间标识，同一标识尽量分到同一端口。
        room: [u8; 16],
        /// 口令对回执值和房间标识的 HMAC-SHA256。
        mac: [u8; 32],
    },
    /// 登记成功。
    Registered {
        /// 玩家要连的中继端口。
        port: u16,
    },
    /// 登记被拒。
    Refused(Refusal),
    /// 转发中的一个数据报。
    Data {
        /// 中继给每个玩家地址编的号。
        session: u32,
        /// 原样的数据报内容。
        payload: &'a [u8],
    },
}

/// 编成一个数据报。
pub fn encode(message: &Message<'_>) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    match message {
        Message::Hello => {
            out.push(1);
            out.resize(HELLO_LEN, 0);
        }
        Message::Challenge { cookie } => {
            out.push(2);
            out.extend_from_slice(cookie);
        }
        Message::Register { cookie, room, mac } => {
            out.push(3);
            out.extend_from_slice(cookie);
            out.extend_from_slice(room);
            out.extend_from_slice(mac);
        }
        Message::Registered { port } => {
            out.push(4);
            out.extend_from_slice(&port.to_le_bytes());
        }
        Message::Refused(why) => {
            out.push(5);
            out.push(match why {
                Refusal::Cookie => 1,
                Refusal::Key => 2,
                Refusal::Full => 3,
            });
        }
        Message::Data { session, payload } => {
            out.push(6);
            out.extend_from_slice(&session.to_le_bytes());
            out.extend_from_slice(payload);
        }
    }
    out
}

/// 解一个数据报；不认识或长度不对返回 `None`。
pub fn decode(data: &[u8]) -> Option<Message<'_>> {
    let rest = data.strip_prefix(MAGIC.as_slice())?;
    let (&kind, body) = rest.split_first()?;
    Some(match kind {
        1 if data.len() >= HELLO_LEN => Message::Hello,
        2 => Message::Challenge {
            cookie: body.try_into().ok()?,
        },
        3 if body.len() == 64 => Message::Register {
            cookie: body[..16].try_into().ok()?,
            room: body[16..32].try_into().ok()?,
            mac: body[32..].try_into().ok()?,
        },
        4 => Message::Registered {
            port: u16::from_le_bytes(body.try_into().ok()?),
        },
        5 => Message::Refused(match body {
            [1] => Refusal::Cookie,
            [2] => Refusal::Key,
            [3] => Refusal::Full,
            _ => return None,
        }),
        6 if body.len() >= 4 => Message::Data {
            session: u32::from_le_bytes(body[..4].try_into().ok()?),
            payload: &body[4..],
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_round_trips() {
        let all = [
            Message::Hello,
            Message::Challenge { cookie: [1; 16] },
            Message::Register {
                cookie: [1; 16],
                room: [2; 16],
                mac: [3; 32],
            },
            Message::Registered { port: 40_017 },
            Message::Refused(Refusal::Key),
            Message::Data {
                session: 7,
                payload: b"abc",
            },
        ];
        for message in &all {
            assert_eq!(decode(&encode(message)).as_ref(), Some(message));
        }
        assert_eq!(decode(b"MWR1\x01"), None, "短的 Hello 不回");
        assert_eq!(decode(b"hello"), None);
    }
}
