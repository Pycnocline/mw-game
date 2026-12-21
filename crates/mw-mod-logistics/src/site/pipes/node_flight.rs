//! 传输节点的在途货物：一包货抽出后按路径长度和管档在管里行进，到点才进目的地。
//!
//! 每格用该档物品管的服务时间，再按节点的提速件缩放（提速件越多越快）。
//! 全部整数、只看游戏时间，所以怎么切分推进结果都一样。在途货物进存档域 `pipes_flights`，
//! 目的地不见了或放不下的货退回源箱，不会消失。

use super::node::NodeSet;
use super::*;
use mw_logistics::logistics_transfer_nodes::{interval_ms, NODE_INTERVAL_MS};
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_logistics::Stack;
use mw_machine::Dropped;

const FLIGHT_VERSION: u8 = 1;

/// 一包在管里走的货。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Flight {
    pub dest: BlockPos,
    pub stack: Stack,
    pub depart_ms: u64,
    pub arrive_ms: u64,
    /// 要走的管格，从贴着节点的一格到贴着目的地的一格。
    pub path: Vec<BlockPos>,
}

/// 画面用：一包在途货现在在哪一格、走到这格的几分之几。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeCargo {
    /// 发出这包货的节点。
    pub node: BlockPos,
    /// 货所在的管格。
    pub at: BlockPos,
    /// 货从哪一格来：路径上一格，第一格时是节点。
    pub from: BlockPos,
    /// 货往哪一格去：路径下一格，最后一格时是目的地。
    pub to: BlockPos,
    /// 在这一格里走了千分之几。
    pub permille: u32,
    /// 走完这一格要多少毫秒。
    pub cell_ms: u32,
    /// 这包货的物品和件数。
    pub stack: Stack,
}

/// 走完整条路径要多少毫秒：各格服务时间之和，按提速件缩放，每格至少 1 毫秒。
pub(super) fn travel_ms(path: &[(BlockPos, u8)], kits: u8) -> u64 {
    let scale = interval_ms(kits);
    path.iter()
        .map(|&(_, tier)| {
            let m = Material {
                class: Class::Metal,
                tier: u32::from(tier),
            };
            let base = u64::from(TierRules.item_segment(m, Size::Standard).service_ms);
            (base * scale / NODE_INTERVAL_MS).max(1)
        })
        .sum::<u64>()
        .max(1)
}

impl Flight {
    pub(super) fn place(
        &self,
        now_ms: u64,
        node: BlockPos,
    ) -> Option<(BlockPos, BlockPos, BlockPos, u32, u32)> {
        let len = self.path.len() as u64;
        if len == 0 {
            return None;
        }
        let span = self.arrive_ms.saturating_sub(self.depart_ms).max(1);
        let done = now_ms.clamp(self.depart_ms, self.arrive_ms) - self.depart_ms;
        let at = (done * len * 1000 / span).min(len * 1000 - 1);
        let i = (at / 1000) as usize;
        let from = i.checked_sub(1).map_or(node, |j| self.path[j]);
        let to = self.path.get(i + 1).copied().unwrap_or(self.dest);
        let cell_ms = (span / len).clamp(1, u64::from(u32::MAX)) as u32;
        Some((self.path[i], from, to, (at % 1000) as u32, cell_ms))
    }
}

struct Cur<'a>(&'a [u8]);

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("节点在途货物存档被截断".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn pos(&mut self) -> Result<BlockPos, String> {
        let mut c = [0i32; 3];
        for v in &mut c {
            *v = self.u32()? as i32;
        }
        Ok(BlockPos::new(c[0], c[1], c[2]))
    }
}

impl Pipes {
    /// 所有节点在途的货现在的位置，给画面读。
    pub fn node_cargo(&self, now_ms: u64) -> Vec<NodeCargo> {
        let set = self.nodes.read().unwrap_or_else(|e| e.into_inner());
        let parked = self.node_flights.iter().map(|(n, f)| (*n, f));
        set.runs
            .iter()
            .map(|r| (r.pos, &r.flights))
            .chain(parked)
            .flat_map(|(node, list)| {
                list.iter().filter_map(move |f| {
                    let (at, from, to, permille, cell_ms) = f.place(now_ms, node)?;
                    Some(NodeCargo {
                        node,
                        at,
                        from,
                        to,
                        permille,
                        cell_ms,
                        stack: f.stack,
                    })
                })
            })
            .collect()
    }

    /// 节点管里在途货物的总数。
    pub(super) fn node_in_transit(&self) -> u32 {
        let set: &NodeSet = &self.nodes.read().unwrap_or_else(|e| e.into_inner());
        let live: u32 = set
            .runs
            .iter()
            .flat_map(|r| &r.flights)
            .map(|f| f.stack.count)
            .sum();
        live + self
            .node_flights
            .values()
            .flatten()
            .map(|f| f.stack.count)
            .sum::<u32>()
    }

    /// 保存所有节点管里的在途货，物品用稳定名称。认不出名称的货存不下，调用方会少一包。
    pub fn save_flights(&self, name: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let set = self.nodes.read().unwrap_or_else(|e| e.into_inner());
        let mut rows: Vec<(BlockPos, &Flight)> = Vec::new();
        for r in &set.runs {
            rows.extend(r.flights.iter().map(|f| (r.pos, f)));
        }
        for (n, list) in &self.node_flights {
            rows.extend(list.iter().map(|f| (*n, f)));
        }
        rows.sort_by_key(|(n, f)| (*n, f.arrive_ms));
        let rows: Vec<_> = rows
            .into_iter()
            .filter_map(|(n, f)| Some((n, f, name(f.stack.item)?)))
            .collect();
        let mut out = vec![FLIGHT_VERSION];
        out.extend((rows.len() as u32).to_le_bytes());
        for (node, f, key) in rows {
            for p in [node, f.dest] {
                for v in [p.x, p.y, p.z] {
                    out.extend(v.to_le_bytes());
                }
            }
            out.extend((key.len() as u16).to_le_bytes());
            out.extend(key.as_bytes());
            out.extend(f.stack.count.to_le_bytes());
            out.extend(f.depart_ms.to_le_bytes());
            out.extend(f.arrive_ms.to_le_bytes());
            out.extend((f.path.len() as u16).to_le_bytes());
            for p in &f.path {
                for v in [p.x, p.y, p.z] {
                    out.extend(v.to_le_bytes());
                }
            }
        }
        out
    }

    /// 读回在途货，须在区块加载之前调用。名称认不出的物品丢掉。
    pub fn load_flights(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        let mut r = Cur(bytes);
        if r.take(1)?[0] != FLIGHT_VERSION {
            return Err("节点在途货物存档版本不认识".into());
        }
        let n = r.u32()?;
        let mut map: BTreeMap<BlockPos, Vec<Flight>> = BTreeMap::new();
        for _ in 0..n {
            let node = r.pos()?;
            let dest = r.pos()?;
            let len = r.u16()? as usize;
            let key = std::str::from_utf8(r.take(len)?)
                .map_err(|_| "物品名不是文本")?
                .to_string();
            let count = r.u32()?;
            let depart_ms = r.u64()?;
            let arrive_ms = r.u64()?;
            let cells = r.u16()?;
            let mut path = Vec::with_capacity(cells as usize);
            for _ in 0..cells {
                path.push(r.pos()?);
            }
            if let Some(item) = id(&key) {
                map.entry(node).or_default().push(Flight {
                    dest,
                    stack: Stack { item, count },
                    depart_ms,
                    arrive_ms,
                    path,
                });
            }
        }
        if !r.0.is_empty() {
            return Err("节点在途货物存档有多余数据".into());
        }
        self.node_flights = map;
        self.dirty = true;
        Ok(())
    }

    /// 重建时把旧节点的在途货接给新节点；节点方块没了的货交还调用方。
    pub(super) fn settle_flights(&mut self) -> Vec<Dropped> {
        let gone: Vec<BlockPos> = self
            .node_flights
            .keys()
            .copied()
            .filter(|c| self.parts.get(c) != Some(&mw_logistics::conduit::Part::TransferNode))
            .collect();
        gone.into_iter()
            .flat_map(|c| {
                let list = self.node_flights.remove(&c).unwrap_or_default();
                list.into_iter().map(move |f| Dropped {
                    pos: c,
                    items: vec![(f.stack.item, f.stack.count)],
                    fluids: Vec::new(),
                })
            })
            .collect()
    }
}
