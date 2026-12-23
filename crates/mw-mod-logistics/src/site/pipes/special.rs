//! 特殊管件：过滤管、限量管和抽取管。方块种类在世界事件里认出，设置记在格子上。
//!
//! 过滤管的名单沿用 `filter.rs` 的入口白名单（最多 9 项）。限量管记每种物品的上限，
//! 重建后落到所在线上：线的入口只取远端还放得下的物品，已在管里的货也算占用，
//! 超出的货留在源端，不会丢，也不会挡住别的物品。

use super::super::nets::slab;
use super::*;
use mw_logistics::conduit::{Part, Special};

const LIMIT_VERSION: u8 = 1;

fn is_node(part: Part) -> bool {
    matches!(part, Part::TransferNode | Part::RouteNode | Part::RouteDesk)
}

impl Pipes {
    /// 这一格是不是限量管。
    pub fn is_limiter(&self, cell: BlockPos) -> bool {
        self.special_at(cell) == Some(Special::Limiter)
    }

    /// 这一格最多能设几项过滤：筛管 9 项，别的管 6 项。
    pub fn filter_max(&self, cell: BlockPos) -> usize {
        if self.special_at(cell) == Some(Special::Filter) {
            mw_logistics::logistics_transfer_nodes::FILTER_MAX
        } else {
            mw_logistics::tag::MAX_FILTER
        }
    }

    /// 一条直链这次不建：它压在传输节点管的格子上，或里面有没设箭头的单向管（方向必须由玩家给出）。
    pub(super) fn chain_blocked(
        &self,
        chain: &Chain,
        covered: &BTreeSet<BlockPos>,
        conduits: &Conduits,
    ) -> bool {
        chain.cells.iter().any(|c| {
            covered.contains(c)
                || (self.specials.get(c) == Some(&Special::Check)
                    && conduits.arrows().get(*c).is_none())
        })
    }

    /// 这一格是哪种特殊管件，普通管返回 `None`。
    pub fn special_at(&self, cell: BlockPos) -> Option<Special> {
        self.specials.get(&cell).copied()
    }

    /// 世界事件里认出特殊管件；管件换成别的种类时清掉旧设置。
    pub(super) fn note_specials(
        &mut self,
        world: &World,
        conduits: &Conduits,
        events: &[WorldEvent],
    ) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    let part = conduits.blocks().part(new);
                    // 节点的源箱和目的地换了，它管的那片管网要重扫。
                    let nodes: Vec<_> = self.nodes_around(pos).collect();
                    for node in nodes {
                        self.touch(true, node);
                    }
                    if part.is_some() || conduits.blocks().part(old).is_some() {
                        self.touch(true, pos);
                    }
                    if conduits.blocks().part(old).is_some_and(Part::is_route)
                        && !part.is_some_and(Part::is_route)
                    {
                        self.forget_route(pos);
                    }
                    match part {
                        Some(p) => self.parts.insert(pos, p),
                        None => self.parts.remove(&pos),
                    };
                    let kind = conduits.blocks().special(new);
                    match kind {
                        Some(k) => self.specials.insert(pos, k),
                        None => self.specials.remove(&pos),
                    };
                    if kind != Some(Special::Extractor) {
                        self.drive_state.remove(&pos);
                    }
                    if kind != Some(Special::Limiter) && self.limits.remove(&pos).is_some() {
                        self.touch(true, pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let blocks = conduits.blocks();
                    let ours = |b| blocks.part(b).is_some() || blocks.special(b).is_some();
                    let Some(chunk) = world.chunk(c).filter(|k| k.present().any(ours)) else {
                        continue;
                    };
                    let origin = c.origin();
                    for (p, id) in chunk.iter() {
                        if let Some(part) = conduits.blocks().part(id) {
                            let at = origin.offset([p.x.into(), p.y.into(), p.z.into()]);
                            self.parts.insert(at, part);
                            self.touch(true, at);
                        }
                        if let Some(k) = conduits.blocks().special(id) {
                            let at = origin.offset([p.x.into(), p.y.into(), p.z.into()]);
                            self.specials.insert(at, k);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // 贴着这一格的传输节点和调度节点。
    fn nodes_around(&self, pos: BlockPos) -> impl Iterator<Item = BlockPos> + '_ {
        drive::neighbours(pos)
            .into_iter()
            .filter(|p| self.parts.get(p).is_some_and(|&p| is_node(p)))
    }

    /// 区块载入或卸载：区块里外的管格和节点都要重扫。
    pub(super) fn touch_chunk(&mut self, chunk: mw_world::ChunkPos) {
        self.scope
            .add_chunk(chunk, self.cells.range(slab(chunk)).copied());
        let parts = self.parts.range(slab(chunk));
        let nodes = parts.filter(|(_, &p)| is_node(p)).map(|(&at, _)| at);
        self.scope.add_chunk(chunk, nodes);
    }

    /// 设一格限量管的每种物品上限；0 清除。非限量管拒绝。
    pub fn set_limit(&mut self, cell: BlockPos, cap: u32) -> Result<(), FilterError> {
        if self.special_at(cell) != Some(Special::Limiter) {
            return Err(FilterError::NotAPipe);
        }
        let changed = if cap == 0 {
            self.limits.remove(&cell).is_some()
        } else {
            self.limits.insert(cell, cap) != Some(cap)
        };
        self.touch(changed, cell);
        Ok(())
    }

    /// 一格限量管上设的上限，没设返回 `None`。
    pub fn limit_at(&self, cell: BlockPos) -> Option<u32> {
        self.limits.get(&cell).copied()
    }

    /// 重建后把上限落到各线：线上多个限量管时取最严（最小）的上限。
    pub(super) fn apply_limits(&mut self) {
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        let lines = self.runs.iter().zip(links.items.iter_mut());
        for (run, link) in lines.filter(|(r, _)| r.fresh) {
            link.line.limit = run
                .chain
                .cells
                .iter()
                .filter_map(|c| self.limits.get(c).copied())
                .min();
        }
    }

    /// 保存所有上限。
    pub fn save_limits(&self) -> Vec<u8> {
        let mut out = vec![LIMIT_VERSION];
        out.extend((self.limits.len() as u32).to_le_bytes());
        for (p, cap) in &self.limits {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            out.extend(cap.to_le_bytes());
        }
        out
    }

    /// 读回上限。
    pub fn load_limits(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("管线限量存档被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != LIMIT_VERSION {
            return Err("管线限量存档版本不认识".into());
        }
        let n = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
        let mut map = BTreeMap::new();
        for _ in 0..n {
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = i32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            }
            let cap = u32::from_le_bytes(take(4)?.try_into().map_err(|_| "长度")?);
            if cap > 0 {
                map.insert(BlockPos::new(c[0], c[1], c[2]), cap);
            }
        }
        if !r.is_empty() {
            return Err("管线限量存档有多余数据".into());
        }
        self.limits = map;
        self.mark_dirty();
        Ok(())
    }
}
