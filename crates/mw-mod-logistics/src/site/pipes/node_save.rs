//! 传输节点的设置与进度存档：提速件数、轮流指针、下次抽取时间。

use super::node::{NodeCfg, NODE_VERSION};
use super::*;
use mw_logistics::logistics_transfer_nodes::BOOST_MAX;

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
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            out.push(c.kits);
            out.extend(c.ptr.to_le_bytes());
            out.extend(c.next_ms.to_le_bytes());
        }
        out
    }

    /// 读回节点设置和进度。
    pub fn load_nodes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("传输节点存档被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != NODE_VERSION {
            return Err("传输节点存档版本不认识".into());
        }
        let n = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
        let mut map = BTreeMap::new();
        for _ in 0..n {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            }
            let kits = take(1)?[0].min(BOOST_MAX);
            let ptr = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            let next_ms = u64::from_le_bytes(take(8)?.try_into().map_err(|_| "长度")?);
            map.insert(
                BlockPos::new(c[0], c[1], c[2]),
                NodeCfg { kits, ptr, next_ms },
            );
        }
        if !r.is_empty() {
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
        self.dirty = true;
        Ok(())
    }
}
