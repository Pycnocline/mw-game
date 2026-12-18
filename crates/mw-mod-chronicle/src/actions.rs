//! 不从载荷读取外部调用者身份，查询路径不调用写接口。
use super::{Archive, Channel};
use mw_bridge::{parse_inbound, Parsed, Query};
use mw_chronicle::{Change, Snapshot};
use mw_runtime::{sites::parse, valid_id, Writer};
pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '!')
}
impl Archive {
    pub fn lookup(&self, who: u64, text: &str) -> Result<Vec<u8>, String> {
        let Parsed::Query(q) = parse_inbound(text) else {
            return Err("仅支持单行的只读查询".into());
        };
        let (name, item) = match q {
            Query::BaseStatus { base } => (base, None),
            Query::Stock { base, item } => (base, Some(item)),
        };
        let (id, ch) = self
            .bases
            .iter()
            .find(|(_, c)| c.name == name && c.readers.contains(&who))
            .ok_or("无查询权限")?;
        let value = match item {
            Some(k) if valid_id(&k) => ch.stock.get(&k).copied().unwrap_or(0).to_string(),
            Some(_) => return Err("物品必须使用稳定名称".into()),
            None => format!(
                "{} 已保留 {} 条变更，{} 条投递待确认",
                ch.name,
                ch.history.len(*id),
                ch.pending.len()
            ),
        };
        Ok(value.into_bytes())
    }
    pub fn host(&mut self, now: u64, text: &str) -> Result<Vec<u8>, String> {
        let words = text.split_ascii_whitespace().collect::<Vec<_>>();
        let [op, base, args @ ..] = words.as_slice() else {
            return Err("需要操作名和基地编号".into());
        };
        let id = parse::<u32>(base)?;
        if let ("base", [name, reader]) = (*op, args) {
            let player = parse(reader)?;
            if player == 0
                || !valid_name(name)
                || self.bases.contains_key(&id)
                || self.bases.values().any(|c| c.name == *name)
            {
                return Err("基地名、编号或初始读者无效".into());
            }
            self.bases.insert(
                id,
                Channel {
                    name: name.to_string(),
                    readers: [player].into(),
                    ..Default::default()
                },
            );
            return Ok(vec![]);
        }
        let ch = self.bases.get_mut(&id).ok_or("未知基地")?;
        match (*op, args) {
            ("grant", [who]) => {
                let who = parse(who)?;
                if who == 0 {
                    return Err("外部身份无效".into());
                }
                ch.readers.insert(who);
            }
            ("revoke", [who]) => {
                ch.readers.remove(&parse::<u64>(who)?);
            }
            ("stock", [k, n]) if valid_id(k) => {
                ch.stock.insert(k.to_string(), parse(n)?);
            }
            ("anchor", [n]) => {
                ch.history
                    .add_snapshot(Snapshot {
                        base: id,
                        at_ms: now,
                        id: parse(n)?,
                    })
                    .map_err(|e| format!("{e:?}"))?;
                ch.changed(now);
            }
            ("record", [x, y, z, key]) if valid_id(key) => {
                let next = u32::try_from(ch.blocks.len()).map_err(|_| "方块名表已满")?;
                let block = ch.labels.get(*key).copied().unwrap_or(next);
                let row = Change {
                    base: id,
                    at_ms: now,
                    x: parse(x)?,
                    y: parse(y)?,
                    z: parse(z)?,
                    block,
                };
                ch.history.record(row).map_err(|e| format!("{e:?}"))?;
                if block == next {
                    ch.labels.insert(key.to_string(), next);
                    ch.blocks.push(key.to_string());
                }
                ch.changed(now);
            }
            ("history", [from, to]) => {
                return Ok(ch.reply(None, ch.history.query(id, parse(from)?, parse(to)?)))
            }
            ("rebuild", [at]) => {
                let (anchor, rows) = ch
                    .history
                    .rebuild_plan(id, parse(at)?)
                    .ok_or("缺少起点快照")?;
                return Ok(ch.reply(Some(anchor), rows));
            }
            ("notify", [event, key, n]) => ch.enqueue(now, parse(event)?, key, parse(n)?)?,
            ("ack", [seq]) => {
                let seq = parse(seq)?;
                if seq == 0 || seq > ch.last_delivery {
                    return Err("不存在该投递号".into());
                }
                ch.pending.remove(&seq);
            }
            _ => return Err("年表命令格式错误".into()),
        }
        Ok(vec![])
    }
}
impl Channel {
    fn reply(&self, anchor: Option<Snapshot>, rows: Vec<Change>) -> Vec<u8> {
        let mut w = Writer::new();
        if let Some(a) = anchor {
            w.u64(a.at_ms).u64(a.id);
        }
        w.u32(rows.len() as u32);
        for r in rows {
            w.u64(r.at_ms)
                .i32(r.x)
                .i32(r.y)
                .i32(r.z)
                .str(&self.blocks[r.block as usize]);
        }
        w.finish()
    }
}
