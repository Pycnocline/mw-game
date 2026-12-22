//! 世界里哪些机器要画立体造型：位置、朝向、此刻的样子。
//!
//! 按区块记着主格，随世界事件增减；样子和光照近处每台每 200 毫秒查一次，远处每秒一次，错开来查；整块看不见的不查。
//! 动作只在开工时走：每台记自己转了多久，停机就停在那个姿势。这些都只用于画面，不进存档。

use crate::game::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, ChunkPos, Registry, Shape, World};
use mw_world::{WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

#[cfg(feature = "factory")]
mod lines;
mod looks;
#[cfg(feature = "factory")]
mod told;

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
    light: [u8; 2],
    clock: Clock,
}

/// 一台机器的动作走到哪了，以及什么时候重查它的样子。
#[derive(Clone, Copy, Default)]
struct Clock {
    look: Look,
    /// 动作走了多久。
    ran_ms: u64,
    /// 上次取用的时刻，和下次重查的时刻。
    seen_ms: u64,
    due_ms: u64,
}

impl Clock {
    /// 该不该重查；该查时顺便定好下次。
    fn due(&mut self, now_ms: u64, every: u64, id: u64) -> bool {
        if self.due_ms > now_ms {
            return false;
        }
        // 头一次查过之后按位置错开，不挤在同一帧。
        let spread = if self.due_ms == 0 { id % every } else { 0 };
        self.due_ms = now_ms + every - spread;
        true
    }

    /// 走到此刻，只在开工时动。
    fn run(&mut self, now_ms: u64) {
        if self.look == Look::Run && self.seen_ms > 0 {
            self.ran_ms = (self.ran_ms + now_ms.saturating_sub(self.seen_ms)) % WRAP_MS;
        }
        self.seen_ms = now_ms;
    }

    fn seconds(&self) -> f32 {
        self.ran_ms as f32 / 1000.
    }
}

/// 当前维度里有造型的机器。
#[derive(Default)]
pub(crate) struct RigStands {
    /// 头一次收到世界事件时从方块表建好。
    kinds: Option<HashMap<BlockId, Kind>>,
    chunks: BTreeMap<ChunkPos, BTreeMap<BlockPos, Spot>>,
    opened: Option<Instant>,
    #[cfg(feature = "factory")]
    lines: Option<lines::Lines>,
    #[cfg(feature = "factory")]
    told: told::Told,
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
            let cells: &[mw_world::body::Cell] = match registry.body(id) {
                Some(Body::Home(cells)) => cells,
                _ => &[],
            };
            let least = |i: usize| cells.iter().map(|c| c.at[i]).min().unwrap_or(0).min(0);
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

    /// 此刻的机器。`every` 答一个区块里隔多久查一次，不用画的区块答 `None`；`probe` 查一台的样子和光照。
    fn stands(
        &mut self,
        now_ms: u64,
        every: impl Fn(ChunkPos) -> Option<u64>,
        mut probe: impl FnMut(BlockPos, &[[i32; 3]; 2]) -> (Look, [u8; 2]),
    ) -> Vec<Stand> {
        let mut out = Vec::new();
        #[cfg(feature = "factory")]
        let mut on_line = std::collections::BTreeSet::new();
        #[cfg(feature = "factory")]
        if let Some(lines) = &mut self.lines {
            let front = [[0, 12, 0], [0, 2, 0]];
            lines.step(now_ms, |pos| probe(pos, &front));
        }
        let spots = self.chunks.iter_mut().filter_map(|(at, spots)| {
            let every = every(*at)?;
            Some(spots.iter_mut().map(move |(pos, spot)| (every, pos, spot)))
        });
        for (every, pos, spot) in spots.flatten() {
            let id = key(*pos);
            if spot.clock.due(now_ms, every, id) {
                (spot.clock.look, spot.light) = probe(*pos, &spot.kind.lit_from);
            }
            spot.clock.run(now_ms);
            #[cfg(feature = "factory")]
            if let Some(clock) = self.lines.as_ref().and_then(|l| l.clock(*pos)) {
                spot.clock.look = clock.look;
                spot.clock.ran_ms = clock.ran_ms;
                on_line.insert(*pos);
            }
            let corner = pos.offset(spot.kind.corner);
            out.push(Stand {
                id,
                rig: spot.kind.rig,
                placed: Placed {
                    at: [corner.x, corner.y, corner.z].map(|v| v as f32),
                    turns: spot.kind.turns,
                    look: spot.clock.look,
                    seconds: spot.clock.seconds(),
                    clock: ((now_ms + id % 4096) % WRAP_MS) as f32 / 1000.,
                    light: spot.light,
                },
            });
        }
        #[cfg(feature = "factory")]
        if let Some(lines) = &self.lines {
            out.extend(lines.strips(&on_line));
        }
        out
    }
}

impl Spot {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            light: [0, 255],
            clock: Clock::default(),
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
        #[cfg(feature = "factory")]
        self.find_lines(events);
    }

    /// 点在 `home` 这台上时该开谁的窗口。
    #[cfg(not(feature = "factory"))]
    pub(crate) fn window_home(&self, home: BlockPos) -> BlockPos {
        home
    }

    /// 材质包里机器造型的形状库；没有造型时为空。
    pub fn rig_crowd(&self) -> Option<mw_scene::voxel::rig::crowd::Crowd> {
        let slots = self.tile_names().into_iter().map(|(i, n)| (n, i)).collect();
        (!self.models.rigs.is_empty()).then(|| self.models.rigs.crowd(&slots))
    }
}

#[cfg(test)]
mod tests;
