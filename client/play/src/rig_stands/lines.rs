//! 排成的压板线怎么画：各件照旧各画各的，但都跟着主机架一起转，另加一条在线上走的钢。
//!
//! 只看方块认线，单机和联机一样。成线规则在 [`mw_machine::press_line`]。

use super::{key, Clock};
use crate::game::VoxelGame;
use mw_machine::press_line::{Found, Line, Part, Parts, MAX_STANDS};
use mw_scene::voxel::models::Models;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};
use mw_world::body::turned;
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, Registry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 一到三台机架的线上走的钢，各用哪份造型。
const STRIPS: [&str; MAX_STANDS] = ["mill_strip_1", "mill_strip_2", "mill_strip_3"];

/// 一条线和它此刻的样子。
struct Running {
    line: Line,
    clock: Clock,
    light: [u8; 2],
}

/// 当前维度里排成的线。
#[derive(Default)]
pub(super) struct Lines {
    parts: Parts,
    /// 各长度的钢：造型编号、东西和南北格数。
    strips: [Option<(u32, [i32; 2])>; MAX_STANDS],
    formed: BTreeMap<BlockPos, Running>,
    /// 线上各件的主格到主机架。
    joined: BTreeMap<BlockPos, BlockPos>,
}

impl Lines {
    pub fn new(registry: &Registry, models: &Models) -> Self {
        let strip = |name: &str| {
            let (at, rig) = models.rigs.find(name)?;
            Some((at, [rig.size[0] as i32, rig.size[2] as i32]))
        };
        Self {
            parts: Parts::new(registry),
            strips: STRIPS.map(strip),
            ..Self::default()
        }
    }

    /// 是不是线上的部件。
    fn is_part(&self, block: BlockId) -> bool {
        self.parts.of(block).is_some()
    }

    /// 有没有线的部件落在 `chunk` 里。
    fn any_in(&self, chunk: ChunkPos) -> bool {
        self.joined.keys().any(|p| p.chunk() == chunk)
    }

    /// 重新认线，还在的线接着原来的姿势走。`spots` 是已载入的全部机器主格。
    fn find(&mut self, world: &World, spots: impl Iterator<Item = BlockPos>) {
        let mut old = std::mem::take(&mut self.formed);
        self.joined.clear();
        for pos in spots {
            let part = world.block(pos).and_then(|b| self.parts.of(b));
            if !matches!(part, Some((Part::Press, _))) {
                continue;
            }
            if let Found::Line(line) = self.parts.line(world, pos) {
                self.joined.extend(line.pieces().map(|(_, at)| (at, pos)));
                let was = old.remove(&pos);
                let (clock, light) = was.map_or_else(Default::default, |r| (r.clock, r.light));
                self.formed.insert(pos, Running { line, clock, light });
            }
        }
    }

    /// 走一步各条线的钟。线很长，主机架看不见时别的部件也可能露着，所以不随区块跳过。
    pub fn step(&mut self, now_ms: u64, mut probe: impl FnMut(BlockPos) -> (Look, [u8; 2])) {
        for (pos, r) in &mut self.formed {
            if r.clock.due(now_ms, 200, key(*pos)) {
                (r.clock.look, r.light) = probe(*pos);
            }
            r.clock.run(now_ms);
        }
    }

    /// 主格在 `home` 的部件跟着哪个钟走。
    pub fn clock(&self, home: BlockPos) -> Option<&Clock> {
        let press = self.joined.get(&home)?;
        self.formed.get(press).map(|r| &r.clock)
    }

    /// 各条线的主机架。
    pub fn presses(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.formed.keys().copied()
    }

    /// 主格在 `home` 的部件所在整条线的主机架。
    pub fn press_of(&self, home: BlockPos) -> Option<BlockPos> {
        self.joined.get(&home).copied()
    }

    /// 正在压的线上走着的钢。`seen` 是这一帧画出来的部件主格。
    pub fn strips<'a>(&'a self, seen: &'a BTreeSet<BlockPos>) -> impl Iterator<Item = Stand> + 'a {
        self.formed.iter().filter_map(move |(press, r)| {
            let line = &r.line;
            let shown = r.clock.look == Look::Run && line.pieces().any(|(_, p)| seen.contains(&p));
            let (rig, [long, deep]) = self.strips[usize::from(line.stands) - 1]?;
            if !shown {
                return None;
            }
            // 朝北时的西北角和东南角，转过去以后取较小的一角。
            let [west, ..] = line.corner();
            let a = turned([west, 0, 0], line.turn);
            let b = turned([west + long - 1, 0, deep - 1], line.turn);
            let low = |i: usize| a[i].min(b[i]) as f32;
            let at = line.start;
            Some(Stand {
                id: key(*press) ^ 1,
                rig,
                placed: Placed {
                    at: [at.x as f32 + low(0), at.y as f32, at.z as f32 + low(2)],
                    turns: (4 - line.turn % 4) % 4,
                    tilt: glam::Quat::IDENTITY,
                    look: Look::Run,
                    seconds: r.clock.seconds(),
                    clock: r.clock.seconds(),
                    light: r.light,
                },
            })
        })
    }
}

impl VoxelGame {
    /// 点在 `home` 这台上时该开谁的窗口：线上的部件都归主机架。
    pub(crate) fn window_home(&self, home: BlockPos) -> BlockPos {
        let lines = self.dim.rigs.lines.as_ref();
        lines.and_then(|l| l.press_of(home)).unwrap_or(home)
    }

    /// 动过压板线的部件，或有区块流入流出时重新认线。
    pub(super) fn find_lines(&mut self, events: &[WorldEvent]) {
        let rigs = &mut self.dim.rigs;
        let new = || Lines::new(&self.registry, &self.models);
        let lines = rigs.lines.get_or_insert_with(new);
        let touched = events.iter().any(|e| match *e {
            WorldEvent::BlockChanged { old, new, .. } => lines.is_part(old) || lines.is_part(new),
            WorldEvent::ChunkLoaded(at) | WorldEvent::ChunkUnloaded(at) => {
                rigs.chunks.contains_key(&at) || lines.any_in(at)
            }
        });
        if touched {
            let spots = rigs.chunks.values().flat_map(|c| c.keys().copied());
            lines.find(self.dim.streamer.world(), spots);
        }
    }
}
