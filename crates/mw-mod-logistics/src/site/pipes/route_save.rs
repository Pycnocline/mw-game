//! 调度网存档：每个节点的模块、扩位件、下单，还有管里的在途货和下次规划时间。
//!
//! 物品按稳定名称存，换了物品表也不会错位；认不出名称的模块或货丢掉。

use super::node_flight::Flight;
use super::route::RouteCfg;
use super::route_codec::{read_plug, write_plug, In, Out};
use super::*;
use mw_logistics::Stack;

const VERSION: u8 = 1;

impl Pipes {
    /// 保存全部调度节点的设置和在途货。
    pub fn save_routes(&self, name: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let set = self.routes.read().unwrap_or_else(|e| e.into_inner());
        let mut o = Out(vec![VERSION]);
        o.0.extend(set.next_ms.to_le_bytes());
        o.0.extend((set.cfgs.len() as u32).to_le_bytes());
        for (pos, cfg) in &set.cfgs {
            o.pos(*pos);
            o.0.push(
                (cfg.node.slots() - mw_pathfind::logistics_routed_pipes_later::BASE_SLOTS) as u8,
            );
            let count_at = o.0.len();
            o.0.push(0);
            let mut n = 0u8;
            for p in cfg.node.plugs() {
                n += u8::from(write_plug(&mut o, p, &name));
            }
            o.0[count_at] = n;
            let orders: Vec<_> = cfg
                .orders
                .iter()
                .filter_map(|(i, c)| Some((name(*i)?, *c)))
                .collect();
            o.0.push(orders.len() as u8);
            for (k, c) in orders {
                o.key(Some(&k));
                o.0.extend(c.to_le_bytes());
            }
        }
        let live = set.runs.iter().map(|r| (r.pos, &r.flights));
        let mut rows: Vec<(BlockPos, &Flight, String)> = live
            .chain(set.parked.iter().map(|(p, f)| (*p, f)))
            .flat_map(|(p, list)| list.iter().map(move |f| (p, f)))
            .filter_map(|(p, f)| Some((p, f, name(f.stack.item)?)))
            .collect();
        rows.sort_by_key(|(p, f, _)| (*p, f.arrive_ms));
        o.0.extend((rows.len() as u32).to_le_bytes());
        for (src, f, key) in rows {
            o.pos(src);
            o.pos(f.dest);
            o.key(Some(&key));
            o.0.extend(f.stack.count.to_le_bytes());
            o.0.extend(f.depart_ms.to_le_bytes());
            o.0.extend(f.arrive_ms.to_le_bytes());
            o.0.extend((f.path.len() as u16).to_le_bytes());
            for p in &f.path {
                o.pos(*p);
            }
        }
        o.0
    }

    /// 读回调度网，须在区块加载之前调用。名称认不出的模块和货丢掉。
    pub fn load_routes(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        let mut r = In(bytes);
        if r.u8()? != VERSION {
            return Err("调度网存档版本不认识".into());
        }
        let next_ms = r.u64()?;
        let mut cfgs = BTreeMap::new();
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            let kits = usize::from(r.u8()?);
            let mut plugs = Vec::new();
            for _ in 0..r.u8()? {
                plugs.extend(read_plug(&mut r, &id)?);
            }
            let mut orders = Vec::new();
            for _ in 0..r.u8()? {
                let item = r.item(&id)?.flatten();
                let count = r.u32()?;
                orders.extend(item.map(|i| (i, count)));
            }
            let mut node = mw_pathfind::logistics_routed_pipes_later::WideNode::new(0);
            for _ in 0..kits.min(mw_pathfind::logistics_routed_pipes_later::SLOT_KITS_MAX) {
                let _ = node.add_kit();
            }
            for p in plugs {
                let _ = node.insert(p);
            }
            cfgs.insert(pos, RouteCfg { node, orders });
        }
        let mut parked: BTreeMap<BlockPos, Vec<Flight>> = BTreeMap::new();
        for _ in 0..r.u32()? {
            let src = r.pos()?;
            let dest = r.pos()?;
            let item = r.item(&id)?.flatten();
            let count = r.u32()?;
            let depart_ms = r.u64()?;
            let arrive_ms = r.u64()?;
            let mut path = Vec::new();
            for _ in 0..r.u16()? {
                path.push(r.pos()?);
            }
            if let Some(item) = item {
                parked.entry(src).or_default().push(Flight {
                    dest,
                    stack: Stack { item, count },
                    depart_ms,
                    arrive_ms,
                    path,
                });
            }
        }
        if !r.0.is_empty() {
            return Err("调度网存档有多余数据".into());
        }
        let mut set = self.routes.write().unwrap_or_else(|e| e.into_inner());
        set.next_ms = next_ms;
        set.cfgs = cfgs;
        set.parked = parked;
        drop(set);
        self.dirty = true;
        Ok(())
    }
}
