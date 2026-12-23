//! 加载票集合的二进制编解码（魔数 `MWT1`，版本号独立校验，拒绝损坏或尾部多余字节）。

use crate::coords::ChunkPos;
use crate::load_tickets::{
    LoadTicket, LoadTickets, TicketBudget, TicketError, TicketSource, LOAD_TICKETS_VERSION,
};

const MAGIC: &[u8; 4] = b"MWT1";

impl LoadTickets {
    /// 编码为带魔数与版本号的规范小端字节序列（按票据编号升序，确定性输出）。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(20 + self.tickets.len() * 40);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&LOAD_TICKETS_VERSION.to_le_bytes());
        out.extend_from_slice(&self.next_id.to_le_bytes());
        out.extend_from_slice(&(self.tickets.len() as u32).to_le_bytes());
        for t in self.tickets.values() {
            out.extend_from_slice(&t.id.to_le_bytes());
            out.push(t.source as u8);
            out.extend_from_slice(&t.owner.to_le_bytes());
            out.extend_from_slice(&t.center.x.to_le_bytes());
            out.extend_from_slice(&t.center.y.to_le_bytes());
            out.extend_from_slice(&t.center.z.to_le_bytes());
            out.push(t.radius_h);
            out.push(t.radius_v);
            match t.expires_at_ms {
                Some(at) => {
                    out.push(1);
                    out.extend_from_slice(&at.to_le_bytes());
                }
                None => out.push(0),
            }
        }
        out
    }

    /// 按默认预算解码加载票集合。
    pub fn decode(bytes: &[u8]) -> Result<Self, TicketError> {
        Self::decode_with_budget(bytes, TicketBudget::default())
    }

    /// 按指定预算解码加载票集合；版本不符、字段非法或存在多余字节时报错。
    pub fn decode_with_budget(bytes: &[u8], budget: TicketBudget) -> Result<Self, TicketError> {
        let mut cur = Cursor::new(bytes);
        let magic = cur.take(4)?;
        if magic != MAGIC {
            return Err(TicketError::Corrupt("魔数不符".into()));
        }
        let version = cur.u32()?;
        if version != LOAD_TICKETS_VERSION {
            return Err(TicketError::Corrupt(format!("不支持的版本号 {version}")));
        }
        let next_id = cur.u64()?;
        let count = cur.u32()? as usize;
        let mut set = Self::new(budget);
        let mut max_id = 0u64;
        for _ in 0..count {
            let id = cur.u64()?;
            if id == 0 || set.tickets.contains_key(&id) {
                return Err(TicketError::Corrupt(format!("非法或重复的票据编号 {id}")));
            }
            let source = TicketSource::from_byte(cur.u8()?)
                .ok_or_else(|| TicketError::Corrupt("未知的票据来源".into()))?;
            let owner = cur.u64()?;
            let center = ChunkPos::new(cur.i32()?, cur.i32()?, cur.i32()?);
            let radius_h = cur.u8()?;
            let radius_v = cur.u8()?;
            let expires_at_ms = match cur.u8()? {
                0 => None,
                1 => Some(cur.u64()?),
                other => return Err(TicketError::Corrupt(format!("非法到期标志 {other}"))),
            };
            let ticket = LoadTicket {
                id,
                source,
                owner,
                center,
                radius_h,
                radius_v,
                expires_at_ms,
            };
            let _ = ticket.try_chunks()?;
            max_id = max_id.max(id);
            set.tickets.insert(id, ticket);
        }
        if !cur.is_empty() {
            return Err(TicketError::Corrupt("存在多余尾字节".into()));
        }
        set.next_id = next_id.max(max_id.saturating_add(1)).max(1);
        set.rebuild_covered();
        Ok(set)
    }
}

struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn new(rest: &'a [u8]) -> Self {
        Self { rest }
    }

    fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], TicketError> {
        let Some((head, tail)) = self.rest.split_at_checked(n) else {
            return Err(TicketError::Corrupt("数据被截断".into()));
        };
        self.rest = tail;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, TicketError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, TicketError> {
        let b: [u8; 4] = self.take(4)?.try_into().expect("4 bytes");
        Ok(u32::from_le_bytes(b))
    }

    fn i32(&mut self) -> Result<i32, TicketError> {
        let b: [u8; 4] = self.take(4)?.try_into().expect("4 bytes");
        Ok(i32::from_le_bytes(b))
    }

    fn u64(&mut self) -> Result<u64, TicketError> {
        let b: [u8; 8] = self.take(8)?.try_into().expect("8 bytes");
        Ok(u64::from_le_bytes(b))
    }
}
