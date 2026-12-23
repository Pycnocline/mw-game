//! 不进厂房的大机器：每个工位自己是一台机器，旁边要挨着控制柜和配电柜才开工。
//!
//! 分组和名额归 `mw-plant-parts`，这里只记世界里有哪些件、把缺配套的机器停下
//! （[`mw_machine::Machine::set_unserved`]）；变压器不是机器，缺配套时断开两边的电网；
//! 批量钻机由宿主拿 [`RigSite::is_unserved`] 去停。进出料、供电和配方都还是机器自己的事。
//! 见过的件写进存档，读档后旁边区块还没载入时照样开工。

use mw_machine::Factory;
use mw_plant_parts::{Module, Piece, Rig, Rigs, Role, Span};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;

/// 一种件做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RigKind {
    /// 工位，以及它要的配套。
    Station(&'static [Module]),
    /// 配套。
    Module(Module),
}

#[derive(Clone, Copy, Debug)]
struct Part {
    name: &'static str,
    kind: RigKind,
    span: Span,
    /// 四个朝向里的第几个。
    turn: u8,
}

/// 世界里全部这样的机器和它们的柜子。
#[derive(Debug, Default)]
pub struct RigSite {
    parts: BTreeMap<BlockId, Part>,
    pieces: BTreeMap<BlockPos, BlockId>,
    /// 玩家关掉的控制柜。
    off: BTreeSet<BlockPos>,
    rigs: Rigs,
}

impl RigSite {
    /// 按方块表认出这些件；名字不带 `base:`，方块表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry, kinds: &[(&'static str, RigKind)]) -> Self {
        let mut parts = BTreeMap::new();
        for &(name, kind) in kinds {
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            for turn in 0..blocks.state(first).map_or(1, |s| s.kind.variants()) {
                let id = BlockId(first.0 + u32::from(turn));
                let span = Span::of(blocks, id);
                let part = Part {
                    name,
                    kind,
                    span,
                    turn,
                };
                parts.insert(id, part);
            }
        }
        Self {
            parts,
            ..Self::default()
        }
    }

    /// `pos` 这一件所在的组；不是这类件为 `None`。
    pub fn rig(&self, pos: BlockPos) -> Option<&Rig> {
        self.rigs.of(pos)
    }

    /// `pos` 这个工位缺配套，不能开工。
    pub fn is_unserved(&self, pos: BlockPos) -> bool {
        self.rig(pos).is_some_and(|r| r.lacking.contains_key(&pos))
    }

    /// `pos` 这台控制柜开着没有；不是控制柜为 `None`。
    pub fn switch(&self, pos: BlockPos) -> Option<bool> {
        let kind = self.parts.get(self.pieces.get(&pos)?)?.kind;
        (kind == RigKind::Module(Module::Control)).then(|| !self.off.contains(&pos))
    }

    /// 开或关 `pos` 这台控制柜；不是控制柜返回 `false`。
    pub fn set_switch(&mut self, factory: &mut Factory, pos: BlockPos, on: bool) -> bool {
        if self.switch(pos).is_none() {
            return false;
        }
        let changed = match on {
            true => self.off.remove(&pos),
            false => self.off.insert(pos),
        };
        if changed {
            self.regroup(factory);
        }
        true
    }

    /// 处理世界变化。区块流出时沿用最后的样子。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let (mut touched, mut seen) = (false, false);
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    touched |= self.put(pos, new);
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    let gone = |p: &BlockPos, id: &BlockId| world.block(*p) != Some(*id);
                    let stale: Vec<_> = self
                        .pieces
                        .iter()
                        .filter(|(p, id)| p.chunk() == at && gone(p, id))
                        .map(|(p, _)| *p)
                        .collect();
                    for pos in stale {
                        self.pieces.remove(&pos);
                        self.off.remove(&pos);
                        touched = true;
                    }
                    if !chunk.present().any(|id| self.parts.contains_key(&id)) {
                        continue;
                    }
                    seen = true;
                    for (p, id) in chunk.iter().filter(|(_, id)| self.parts.contains_key(id)) {
                        let cell = |c: i32, l: u8| c * CHUNK_SIZE + i32::from(l);
                        let pos = BlockPos::new(cell(at.x, p.x), cell(at.y, p.y), cell(at.z, p.z));
                        touched |= self.pieces.insert(pos, id) != Some(id);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched {
            self.regroup(factory);
        } else if seen {
            self.relink(factory);
        }
    }

    /// `pos` 换成了 `block`；和这类件无关时返回 `false`。
    fn put(&mut self, pos: BlockPos, block: BlockId) -> bool {
        if self.parts.contains_key(&block) {
            self.pieces.insert(pos, block);
            return true;
        }
        // 拆掉的控制柜重新放下时是开着的。
        self.off.remove(&pos);
        self.pieces.remove(&pos).is_some()
    }

    fn regroup(&mut self, factory: &mut Factory) {
        let piece = |(&pos, block): (&BlockPos, &BlockId)| {
            let part = self.parts.get(block)?;
            let role = match part.kind {
                RigKind::Station(needs) => Role::Station { tag: 0, needs },
                RigKind::Module(kind) => Role::Module(kind),
            };
            let span = part.span;
            Some((pos, Piece { span, role }))
        };
        self.rigs = Rigs::assemble(self.pieces.iter().filter_map(piece), &self.off);
        self.relink(factory);
    }

    /// 把缺不缺配套告诉每台机器；机器晚于存档出现时靠它补上。
    pub fn relink(&self, factory: &mut Factory) {
        let mut transformers = Vec::new();
        for (&pos, &block) in &self.pieces {
            let Some(rig) = self.rigs.of(pos).filter(|r| r.stations.contains_key(&pos)) else {
                continue;
            };
            let unserved = rig.lacking.contains_key(&pos);
            if factory.cables.is_transformer(block) {
                transformers.push((pos, unserved));
                continue;
            }
            let Some(id) = factory.machines.machine_at(pos) else {
                continue;
            };
            if factory.plant.machine(id).is_unserved() != unserved {
                factory.plant.machine_mut(id).set_unserved(unserved);
            }
        }
        factory.hold_transformers(transformers);
    }

    /// 存档字节：版本，然后每件一行：主格坐标、朝向、是否关着、名字长度和名字。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        for (pos, id) in &self.pieces {
            let Some(part) = self.parts.get(id) else {
                continue;
            };
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            let off = self.off.contains(pos);
            out.extend([part.turn, off.into(), part.name.len() as u8]);
            out.extend(part.name.as_bytes());
        }
        out
    }

    /// 读回存档；方块表里已经没有的件跳过。
    pub fn load(&mut self, factory: &mut Factory, bytes: &[u8]) -> Result<(), String> {
        let (&version, mut rest) = bytes.split_first().ok_or("组件机器状态为空")?;
        if version != VERSION {
            return Err("组件机器状态版本不对".into());
        }
        let (mut pieces, mut off) = (BTreeMap::new(), BTreeSet::new());
        while !rest.is_empty() {
            let (row, tail) = rest.split_at_checked(15).ok_or("组件机器状态长度不对")?;
            let int = |i: usize| i32::from_le_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]]);
            let pos = BlockPos::new(int(0), int(4), int(8));
            let (name, tail) = tail
                .split_at_checked(row[14].into())
                .ok_or("组件机器状态长度不对")?;
            rest = tail;
            let same = |p: &Part| p.turn == row[12] && p.name.as_bytes() == name;
            let Some((&id, _)) = self.parts.iter().find(|(_, p)| same(p)) else {
                continue;
            };
            pieces.insert(pos, id);
            if row[13] != 0 {
                off.insert(pos);
            }
        }
        (self.pieces, self.off) = (pieces, off);
        self.regroup(factory);
        Ok(())
    }
}
