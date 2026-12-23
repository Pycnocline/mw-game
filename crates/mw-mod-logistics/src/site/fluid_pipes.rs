//! 世界里的流体管：把储罐和机器的流体口连成线，液体随工厂时钟流动。
//!
//! 和物品管（`pipes.rs`）同一套做法：记着世界里有哪些流体管格子，格子、端点、标签
//! 或箭头变了就重新扫描受影响的管网、换线（`rebuild.rs`），没变的线原样沿用。重建时管里的液体先退回源端，
//! 放不下的交还调用方，不会消失。端点是储罐方块和机器；机器取第一个输出罐当源、
//! 第一个输入罐当目标。

use super::conduits::Conduits;
use super::containers::Containers;
use super::nets::{slab, Nets, Rescan, Scope};
use super::track;
use super::transit::{self, Parked, Payload, Route};
use mw_logistics::arrow::WithArrows;
use mw_logistics::client::{FluidLink, Shared};
use mw_logistics::conduit::Family;
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::{LinkSet, SharedLinks};
use mw_logistics::net::{scan, Chain, Ends};
use mw_logistics::store::Tank;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::{Dropped, Factory};
use mw_world::{BlockId, BlockPos, ChunkPos, World, WorldEvent};
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

/// 线的一端接的是什么。储罐带上存储的身份，拆了重放的新储罐不会被当成旧的。
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Machine(usize),
    Tank(BlockPos, usize),
}

struct Run {
    /// 所在分组的身份，线按它升序排。
    head: BlockPos,
    chain: Chain,
    ends: (End, End),
    tanks: (Shared<Tank>, Shared<Tank>),
}

impl PartialEq for Run {
    fn eq(&self, other: &Self) -> bool {
        self.chain == other.chain && self.ends == other.ends
    }
}

/// 机器和储罐都是端点，储罐是容器：从储罐流向机器。
struct WorldEnds<'a> {
    factory: &'a Factory,
    tanks: &'a super::tanks::Tanks,
    world: &'a World,
}

impl Ends for WorldEnds<'_> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.is_container(p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.tanks.is_tank(self.world, p)
    }
}

/// 在世界方块上维护端点和在途运输的线集。
pub struct FluidPipes {
    links: Shared<LinkSet>,
    runs: Vec<Run>,
    cells: BTreeSet<BlockPos>,
    nets: Nets,
    /// 有事件要求重建。
    dirty: bool,
    /// 重建时要重扫的范围。区块卸载不记范围、不触发重建，保留现有管线继续流动。
    scope: Scope,
    parked: Parked<mw_logistics::fluid::FluidLineState>,
    /// 搬家时断开的线里的液体，下次重建时交还。
    cut: Vec<Dropped>,
}

impl FluidPipes {
    /// 把一个线集挂到工厂上，之后只在里面换线。
    pub fn new(factory: &mut Factory) -> Self {
        let links: Shared<LinkSet> = Arc::new(RwLock::new(LinkSet::default()));
        factory
            .plant
            .add_client(Box::new(SharedLinks(links.clone())));
        Self {
            links,
            runs: Vec::new(),
            cells: BTreeSet::new(),
            nets: Nets::default(),
            dirty: false,
            scope: Scope::default(),
            parked: Parked::new(),
            cut: Vec::new(),
        }
    }

    /// 世界事件：记下流体管格子，有变化就标记要重建。
    pub fn note(&mut self, world: &World, conduits: &Conduits, events: &[WorldEvent]) {
        let is_pipe = |id: BlockId| {
            conduits
                .blocks()
                .get(id)
                .is_some_and(|(f, _)| f == Family::FluidPipe)
        };
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if track::track(&mut self.cells, pos, is_pipe(old), is_pipe(new)) {
                        self.dirty = true;
                        self.scope.add(pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    track::scan_chunk(world, c, &mut self.cells, &is_pipe);
                    self.touch_chunk(c);
                    self.dirty = true;
                }
                // 区块卸载保留上一次载全的管线继续流动，等重新载入或已载入部分变动时再复核。
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    fn touch_chunk(&mut self, chunk: ChunkPos) {
        self.scope
            .add_chunk(chunk, self.cells.range(slab(chunk)).copied());
    }

    /// 这一格是不是流体管。
    pub fn has_cell(&self, cell: BlockPos) -> bool {
        self.cells.contains(&cell)
    }

    /// 要重建，并且重扫全部管网。
    pub fn mark_dirty(&mut self) {
        self.mark(&Scope::everything());
    }

    /// 标签或箭头在这个范围里变了，要重建。
    pub fn mark(&mut self, scope: &Scope) {
        self.dirty = true;
        self.scope.merge(scope);
    }

    /// 下次重建时重扫全部，但不因此触发重建。给增量重扫当对照。
    #[cfg(test)]
    pub(in crate::site) fn rescan_all(&mut self) {
        self.scope = Scope::everything();
    }
}

mod fluid_transit;

mod ends;
mod haul;
mod rebuild;
use ends::{end_alive, link_for, open_end, open_parked_end};
