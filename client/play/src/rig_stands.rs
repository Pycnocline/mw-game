//! 世界里哪些机器要画立体造型：位置、朝向、此刻的样子。
//!
//! 按区块记着主格，随世界事件增减；样子和光照每台每 200 毫秒查一次，错开来查。
//! 动作只在开工时走：每台记自己转了多久，停机就停在那个姿势。这些都只用于画面，不进存档。

use crate::game::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, ChunkPos, Registry, Shape, World};
use mw_world::{WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

/// 隔多少毫秒重新查一次样子和光照。
const LOOK_MS: u64 = 200;
/// 动作时间转满这么久归零，免得数字大了以后动作发抖。
const WRAP_MS: u64 = 3_600_000;

/// 一种朝向的机器怎么摆。
#[derive(Clone, Copy)]
struct Kind {
    rig: u32,
    turns: u8,
    /// 占地的西、下、北角相对主格。
    corner: [i32; 3],
    /// 机身正上方、正面外侧那两格，取光用。
    lit_from: [[i32; 3]; 2],
}

#[derive(Clone, Copy)]
struct Spot {
    kind: Kind,
    look: Look,
    light: [u8; 2],
    /// 动作走了多久。
    ran_ms: u64,
    /// 上次取用的时刻，和下次重查的时刻。
    seen_ms: u64,
    due_ms: u64,
}

/// 当前维度里有造型的机器。
#[derive(Default)]
pub(crate) struct RigStands {
    /// 头一次收到世界事件时从方块表建好。
    kinds: Option<HashMap<BlockId, Kind>>,
    chunks: BTreeMap<ChunkPos, BTreeMap<BlockPos, Spot>>,
    opened: Option<Instant>,
}

/// 有造型的方块不再画方块本身，也不挡邻面；碰撞和点选按整格算。
pub(crate) fn hide_blocks(registry: &mut Registry, models: &Models) -> Result<(), String> {
    for (name, ..) in models.rigs.blocks() {
        let Some(id) = registry.lookup(name) else {
            continue;
        };
        for id in family(registry, id) {
            registry.set_shape(id, Shape::Full)?;
            registry.update(id, |def| (def.visible, def.opaque) = (false, false))?;
        }
    }
    Ok(())
}

/// 同一台机器的各个朝向，朝北在前。
fn family(registry: &Registry, id: BlockId) -> Vec<BlockId> {
    let count = registry.state(id).map_or(1, |s| s.kind.variants());
    (0..u32::from(count)).map(|i| BlockId(id.0 + i)).collect()
}

fn kinds_of(registry: &Registry, models: &Models) -> HashMap<BlockId, Kind> {
    let mut kinds = HashMap::new();
    for (name, rig, shape) in models.rigs.blocks() {
        let Some(first) = registry.lookup(name) else {
            continue;
        };
        for (turn, id) in (0u8..).zip(family(registry, first)) {
            let cells: &[[i32; 3]] = match registry.body(id) {
                Some(Body::Home(cells)) => cells,
                _ => &[],
            };
            let least = |i: usize| cells.iter().map(|c| c[i]).min().unwrap_or(0).min(0);
            kinds.insert(
                id,
                Kind {
                    rig,
                    // 朝向编号顺时针数，造型的转角逆时针数。
                    turns: (4 - turn % 4) % 4,
                    corner: [least(0), 0, least(2)],
                    lit_from: [
                        [0, shape.size[1] as i32, 0],
                        mw_world::body::turned([0, 0, -1], turn),
                    ],
                },
            );
        }
    }
    kinds
}

impl RigStands {
    /// 报告世界的变化。
    fn note(&mut self, world: &World, kinds: &HashMap<BlockId, Kind>, events: &[WorldEvent]) {
        if kinds.is_empty() {
            return;
        }
        for e in events {
            match *e {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if let Some(kind) = kinds.get(&new) {
                        let spots = self.chunks.entry(pos.chunk()).or_default();
                        spots.insert(pos, Spot::new(*kind));
                    } else if kinds.contains_key(&old) {
                        self.forget(pos);
                    }
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    self.chunks.remove(&at);
                    if !chunk.present().any(|id| kinds.contains_key(&id)) {
                        continue;
                    }
                    let spots = chunk.iter().filter_map(|(p, id)| {
                        let cell = |c: i32, l: u8| c * CHUNK_SIZE + i32::from(l);
                        let pos = BlockPos::new(cell(at.x, p.x), cell(at.y, p.y), cell(at.z, p.z));
                        Some((pos, Spot::new(*kinds.get(&id)?)))
                    });
                    let spots = spots.collect();
                    self.chunks.insert(at, spots);
                }
                WorldEvent::ChunkUnloaded(at) => {
                    self.chunks.remove(&at);
                }
            }
        }
    }

    fn forget(&mut self, pos: BlockPos) {
        if let Some(spots) = self.chunks.get_mut(&pos.chunk()) {
            spots.remove(&pos);
            if spots.is_empty() {
                self.chunks.remove(&pos.chunk());
            }
        }
    }

    /// 此刻的全部机器。`probe` 查一台的样子和光照，每台隔一会儿才查一次。
    fn stands(
        &mut self,
        now_ms: u64,
        mut probe: impl FnMut(BlockPos, &[[i32; 3]; 2]) -> (Look, [u8; 2]),
    ) -> Vec<Stand> {
        let mut out = Vec::new();
        for (pos, spot) in self.chunks.values_mut().flatten() {
            let id = key(*pos);
            if spot.due_ms <= now_ms {
                (spot.look, spot.light) = probe(*pos, &spot.kind.lit_from);
                // 头一次查过之后按位置错开，不挤在同一帧。
                let spread = if spot.due_ms == 0 { id % LOOK_MS } else { 0 };
                spot.due_ms = now_ms + LOOK_MS - spread;
            }
            if spot.look == Look::Run && spot.seen_ms > 0 {
                spot.ran_ms = (spot.ran_ms + now_ms.saturating_sub(spot.seen_ms)) % WRAP_MS;
            }
            spot.seen_ms = now_ms;
            let corner = pos.offset(spot.kind.corner);
            out.push(Stand {
                id,
                rig: spot.kind.rig,
                placed: Placed {
                    at: [corner.x, corner.y, corner.z].map(|v| v as f32),
                    turns: spot.kind.turns,
                    look: spot.look,
                    seconds: spot.ran_ms as f32 / 1000.,
                    clock: ((now_ms + id % 4096) % WRAP_MS) as f32 / 1000.,
                    light: spot.light,
                },
            });
        }
        out
    }
}

impl Spot {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            look: Look::Idle,
            light: [0, 255],
            ran_ms: 0,
            seen_ms: 0,
            due_ms: 0,
        }
    }
}

/// 位置的稳定编号。
fn key(p: BlockPos) -> u64 {
    let mix = |h: u64, v: i32| (h ^ u64::from(v as u32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let h = mix(mix(mix(0, p.x), p.y), p.z);
    h ^ (h >> 31)
}

impl VoxelGame {
    /// 报告当前维度这一帧的世界变化。
    pub(crate) fn note_rigs(&mut self, events: &[WorldEvent]) {
        let kinds = self.dim.rigs.kinds.take();
        let kinds = kinds.unwrap_or_else(|| kinds_of(&self.registry, &self.models));
        self.dim
            .rigs
            .note(self.dim.streamer.world(), &kinds, events);
        self.dim.rigs.kinds = Some(kinds);
    }

    /// 已载入区块里全部有造型的机器，画面用。
    pub fn rig_stands(&mut self) -> Vec<Stand> {
        let mut rigs = std::mem::take(&mut self.dim.rigs);
        // 联机时没有本地模拟的钟，用真实时间；这里只决定画面。
        let now_ms = match self.dim.simulation.now_ms() {
            0 => rigs
                .opened
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_millis() as u64,
            ms => ms,
        };
        let mut out = rigs.stands(now_ms, |pos, lit_from| {
            let level = |off: &[i32; 3]| {
                let p = pos.offset(*off);
                self.light_at(glam::IVec3::new(p.x, p.y, p.z))
            };
            let lit = lit_from.iter().filter_map(level);
            let light = lit.fold([0; 2], |[b, s]: [u8; 2], l| {
                [b.max(l.block * 17), s.max(l.sky * 17)]
            });
            (self.machine_look(pos), light)
        });
        self.dim.rigs = rigs;
        // 指挥视角切开时，立在切面以上的整台不画。
        if let Some(top) = self.cutaway() {
            out.retain(|s| s.placed.at[1] <= top as f32);
        }
        out
    }

    /// 材质包里机器造型的形状库；没有造型时为空。
    pub fn rig_crowd(&self) -> Option<mw_scene::voxel::rig::crowd::Crowd> {
        let slots = self.tile_names().into_iter().map(|(i, n)| (n, i)).collect();
        (!self.models.rigs.is_empty()).then(|| self.models.rigs.crowd(&slots))
    }

    #[cfg(not(feature = "factory"))]
    fn machine_look(&self, _: BlockPos) -> Look {
        Look::Idle
    }

    /// 在生产就转；产物堵住、等级不够、电压不对亮故障；其余停着等料。联机时本机没有机器状态，都画成停着。
    #[cfg(feature = "factory")]
    fn machine_look(&self, pos: BlockPos) -> Look {
        use mw_machine::Diagnosis as D;
        use mw_power::{TermStatus as T, Wait};
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Look::Idle;
        };
        match factory.industry.shop.diagnose(pos) {
            Some(D::Running) => Look::Run,
            Some(D::OutputBlocked(_) | D::FluidBlocked(_) | D::TierTooLow) => Look::Fault,
            Some(D::NoPower(Wait::Status(T::Overvoltage | T::TierTooLow | T::TierConflict))) => {
                Look::Fault
            }
            Some(_) => Look::Idle,
            None => match factory.industry.generator_status(pos) {
                Some(g) if g.output > 0 => Look::Run,
                _ => Look::Idle,
            },
        }
    }
}

#[cfg(test)]
mod tests;
