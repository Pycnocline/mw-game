//! 年表的局部方块序号与稳定名称一起保存。每个通道单独持久化权限、限流余量和待重试消息。
use super::{actions::valid_name, Archive, Channel, Pending};
use mw_bridge::{Backoff, Outbox};
use mw_chronicle::Chronicle;
use mw_runtime::{valid_id, Reader, Writer};
use std::collections::BTreeSet;
impl Archive {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.bases.len() as u32);
        for (&id, c) in &self.bases {
            w.u32(id).str(&c.name).u32(c.readers.len() as u32);
            for &k in &c.readers {
                w.u64(k);
            }
            w.u32(c.stock.len() as u32);
            for (k, n) in &c.stock {
                w.str(k).u64(*n);
            }
            w.u32(c.blocks.len() as u32);
            for k in &c.blocks {
                w.str(k);
            }
            w.bytes(&c.history.encode())
                .bytes(&c.queue.encode())
                .u64(c.last_event)
                .str(&c.last_payload)
                .u64(c.last_delivery)
                .u64(c.expired);
            for due in [c.poll_at, c.notify_at, c.prune_at] {
                w.u64(due.unwrap_or(0));
            }
            w.u32(c.pending.len() as u32);
            for (seq, p) in &c.pending {
                w.u64(*seq).u32(p.attempt).u64(p.at).str(&p.text);
            }
        }
        w.finish()
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(bytes);
        let mut archive = Self::default();
        let mut names = BTreeSet::new();
        for _ in 0..d.u32()? {
            let id = d.u32()?;
            let name = d.str()?;
            if !valid_name(name) || !names.insert(name) || archive.bases.contains_key(&id) {
                return Err("无效或重复的基地".into());
            }
            let mut c = Channel {
                name: name.to_string(),
                ..Default::default()
            };
            for _ in 0..d.u32()? {
                let who = d.u64()?;
                if who == 0 || !c.readers.insert(who) {
                    return Err("读者权限无效".into());
                }
            }
            for _ in 0..d.u32()? {
                let key = d.str()?;
                if !valid_id(key) || c.stock.insert(key.into(), d.u64()?).is_some() {
                    return Err("无效库存快照".into());
                }
            }
            for i in 0..d.u32()? {
                let key = d.str()?;
                if !valid_id(key) || c.labels.insert(key.into(), i).is_some() {
                    return Err("无效方块名表".into());
                }
                c.blocks.push(key.into());
            }
            c.history = Chronicle::decode(d.bytes()?).map_err(|e| format!("{e:?}"))?;
            if c.history
                .query(id, 0, u64::MAX)
                .iter()
                .any(|r| r.block as usize >= c.blocks.len())
            {
                return Err("年表缺少方块名称".into());
            }
            c.queue = Outbox::decode(d.bytes()?).map_err(|e| format!("{e:?}"))?;
            c.last_event = d.u64()?;
            c.last_payload = d.str()?.to_string();
            c.last_delivery = d.u64()?;
            c.expired = d.u64()?;
            let due = |n| (n != 0).then_some(n);
            c.poll_at = due(d.u64()?);
            c.notify_at = due(d.u64()?);
            c.prune_at = due(d.u64()?);
            for _ in 0..d.u32()? {
                let seq = d.u64()?;
                let attempt = d.u32()?;
                let at = d.u64()?;
                let text = d.str()?.to_string();
                if seq == 0
                    || seq > c.last_delivery
                    || Backoff::delay_ms(attempt).is_none()
                    || at == 0
                    || text.is_empty()
                    || text.chars().any(char::is_control)
                    || c.pending
                        .insert(seq, Pending { attempt, at, text })
                        .is_some()
                {
                    return Err("无效的待投递记录".into());
                }
            }
            archive.bases.insert(id, c);
        }
        if !d.is_empty() {
            return Err("年表尾部存在多余数据".into());
        }
        Ok(archive)
    }
}
