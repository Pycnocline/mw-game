//! 传输节点的设置与进度存档：提速件数、轮流指针、下次抽取时间。

use super::node::{NodeCfg, NODE_VERSION};
use super::route_codec::In;
use super::*;
use mw_logistics::logistics_transfer_nodes::BOOST_MAX;
use mw_world::put_pos;

impl Pipes {
    /// 保存所有节点的设置和进度。
    pub fn save_nodes(&self) -> Vec<u8> {
        let mut rows = self.node_cfg.clone();
        for r in &self.nodes.read().unwrap_or_else(|e| e.into_inner()).runs {
            rows.insert(r.pos, r.cfg);
        }
        let mut out = vec![NODE_VERSION];
        out.extend((rows.len() as u32).to_le_bytes());
        for (p, c) in rows {
            put_pos(&mut out, p);
            out.push(c.kits);
            out.extend(c.ptr.to_le_bytes());
            out.extend(c.next_ms.to_le_bytes());
        }
        out
    }

    /// 读回节点设置和进度。
    pub fn load_nodes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = In(bytes);
        if r.u8()? != NODE_VERSION {
            return Err("传输节点存档版本不认识".into());
        }
        let n = r.u32()?;
        let mut map = BTreeMap::new();
        for _ in 0..n {
            let pos = r.pos()?;
            let kits = r.u8()?.min(BOOST_MAX);
            let ptr = r.u32()?;
            let next_ms = r.u64()?;
            map.insert(pos, NodeCfg { kits, ptr, next_ms });
        }
        if !r.0.is_empty() {
            return Err("传输节点存档有多余数据".into());
        }
        self.node_cfg = map;
        let mut set = self.nodes.write().unwrap_or_else(|e| e.into_inner());
        for run in &mut set.runs {
            if let Some(c) = self.node_cfg.get(&run.pos) {
                run.cfg = *c;
            }
        }
        drop(set);
        self.mark_dirty();
        Ok(())
    }
}
