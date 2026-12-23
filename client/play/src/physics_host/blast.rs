//! 单机的爆炸宿主：引信、连锁与冲击波由 `mw-mod-blast` 独占，本文件只做接线。
//!
//! - 时间：整数游戏毫秒交给 [`BlastState::advance`]。有东西在炸时与物理按爆炸的步长轮流推进，
//!   见 [`Frame::nature`]：沙子落到哪、炸到哪都只看游戏时间，与帧率无关。
//! - 写格子：每步炸掉的格子按当下的方块核对一遍（有状态的、刚换成别的方块的都不动），
//!   再按区块成批写进世界，光照与网格各区块只重建一次。
//! - 掉落：只留一部分并合成几堆，见 [`Spoils`]；创造模式不掉落。
//! - 载入：波经过的区块没载入时整个爆炸停下等，见 `mw-mod-blast` 的 `hold.rs`。
//! - 伤害：推进之后按玩家和生物所在格子的波强度结算一次，墙后绕不到的地方不受伤。
//! - 存档：状态域 [`BLAST_DOMAIN`] 每个维度各一份，炸到一半存档也接得上。停放的维度不推进。

mod settle;
mod torch;

use super::{Cells, Physics};
use crate::dropped::Dropped;
use crate::pack_ctx::PackEvent;
use crate::production::Frame;
use crate::survival::Mode;
use crate::VoxelGame;
use mw_mod_blast::{
    decode_v1, encode_v1, BlastRead, BlastState, Cell, ChunkCells, Exposure, Pos, Rules,
    CHARGE_BLOCK, CHARGE_LIT_BLOCK, MAX_STEPS, STEP_MS,
};
use mw_mod_terrain::TerrainState;
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, LocalPos, Registry, World, AIR,
};
use std::collections::BTreeMap;

/// 单机存档里爆炸状态的域名，存储域名不许冒号。
pub(crate) const BLAST_DOMAIN: &str = "base_blast";

/// 一个维度实例的爆炸状态。
#[derive(Default)]
pub(crate) struct Blast {
    state: BlastState,
    /// 按方块编号查的阻力与去向，首次用到时建。
    rules: Rules,
    player: Exposure,
    actors: BTreeMap<u64, Exposure>,
    pub(crate) booms: crate::booms::Booms,
    /// 这一帧挨炸的生物，下一帧随玩法包推进一起广播，由管着它们生命的包结算。
    pub(crate) struck: Vec<PackEvent>,
}

struct Ground<'a> {
    world: &'a World,
    rules: &'a Rules,
}

impl BlastRead for Ground<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let block = self.world.block(BlockPos::new(p[0], p[1], p[2]))?;
        Some(self.rules.cell(block))
    }

    fn chunk(&self, c: Pos, out: &mut ChunkCells) -> bool {
        let Some(chunk) = self.world.chunk(ChunkPos::new(c[0], c[1], c[2])) else {
            return false;
        };
        for ((_, block), cell) in chunk.iter().zip(out.iter_mut()) {
            *cell = self.rules.cell(block);
        }
        true
    }
}

fn rules(reg: &Registry) -> Rules {
    let mut plain = Registry::new();
    let known = mw_worldgen::Palette::register(&mut plain)
        .and_then(|_| mw_sandbox::blocks::register_basic_blocks(&mut plain))
        .and_then(|_| mw_sandbox::doors::register_door_blocks(&mut plain))
        .and_then(|_| mw_sandbox::construction::register_construction_blocks(&mut plain));
    if let Err(e) = known {
        eprintln!("爆炸查表建不全，认不出的方块按炸不坏处理：{e}");
    }
    Rules::new(reg, |name| plain.lookup(name).is_some())
}

impl Blast {
    pub(crate) fn fresh(now_ms: u64) -> Self {
        Self {
            state: BlastState::at(now_ms),
            ..Self::default()
        }
    }

    /// 读本维度的状态。读不出时从空状态开始：没炸完的部分就此停下，不拒绝开档。
    pub(crate) fn open(bytes: Option<Vec<u8>>, now_ms: u64) -> Self {
        let mut blast = Self::fresh(now_ms);
        match bytes.as_deref().map(decode_v1) {
            Some(Ok(mut state)) => {
                state.skip_to(now_ms);
                state.drop_backlog();
                blast.state = state;
            }
            Some(Err(e)) => eprintln!("存档里的爆炸状态读不出，已跳过：{e}"),
            None => {}
        }
        blast
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        store
            .write_state(BLAST_DOMAIN, &encode_v1(&self.state))
            .map_err(|e| e.to_string())
    }

    /// 点燃一批炸药，见 [`BlastState::ignite`]。
    fn ignite(&mut self, world: &World, reg: &Registry, sites: &[Pos], fuse_ms: u64) -> usize {
        self.prepare(reg);
        let ground = Ground {
            world,
            rules: &self.rules,
        };
        self.state.ignite(&ground, sites, fuse_ms)
    }

    fn prepare(&mut self, reg: &Registry) {
        if self.rules.len() != reg.len() {
            self.rules = rules(reg);
        }
    }
}

/// 马上要炸的炸药换成点着的样子。
fn arm(
    world: &World,
    reg: &Registry,
    armed: &[Pos],
    edits: &mut BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>>,
) {
    let ids = (reg.lookup(CHARGE_BLOCK), reg.lookup(CHARGE_LIT_BLOCK));
    let (Some(plain), Some(lit)) = ids else {
        return;
    };
    for &p in armed {
        let at = BlockPos::new(p[0], p[1], p[2]);
        if world.block(at) == Some(plain) {
            edits.entry(at.chunk()).or_default().push((at.local(), lit));
        }
    }
}

impl Frame<'_> {
    /// 把物理和爆炸一起推进到 `time.to`，返回碎掉的方块变成的物品和有没有炸到东西。
    ///
    /// 有东西在炸时在每个爆炸步的边界上停一下：物理先走到边界，再走一步爆炸，
    /// 炸开的格子当场交给物理。一帧横跨几步与分几帧走完，两边看到的先后相同。
    pub(crate) fn nature(
        &mut self,
        terrain: &mut TerrainState,
        items: &mw_items::ItemRegistry,
        time: Interval,
    ) -> (Vec<Dropped>, bool) {
        self.physics.blast.state.skip_to(time.from);
        let (mut drops, mut any) = (Vec::new(), false);
        let mut edge = time.from;
        while !self.physics.blast.state.is_idle() {
            edge = (edge / STEP_MS + 1) * STEP_MS;
            // 一帧太长（卡顿补算）时最后一段并作一次，欠下的步数由爆炸域自己分摊。
            let last = edge >= time.from + u64::from(MAX_STEPS) * STEP_MS;
            let stop = if last { time.to } else { edge.min(time.to) };
            drops.extend(self.physics_to(terrain, items, stop));
            any |= self.blast_to(stop);
            if stop == time.to {
                return (drops, any);
            }
        }
        drops.extend(self.physics_to(terrain, items, time.to));
        self.blast_to(time.to);
        (drops, any)
    }

    /// 把爆炸推进到 `to`，写进世界并留下掉落。返回有没有炸到东西。
    fn blast_to(&mut self, to: u64) -> bool {
        let Physics {
            state: physics,
            own,
            blast,
            ..
        } = &mut *self.physics;
        blast.prepare(self.registry);
        let mut any = false;
        let ground = Ground {
            world: self.streamer.world(),
            rules: &blast.rules,
        };
        let steps = blast.state.advance(&ground, to);
        self.times.lap("blast.wave");
        let survival = self.survival.as_ref();
        let drops = survival.is_some_and(|s| s.mode == Mode::Survival);
        for blown in steps {
            any = true;
            blast.booms.record(&blown.fired);
            let world = self.streamer.world_mut();
            let (air, spoils) = blast.rules.wreck(
                &blown,
                |p| world.block(BlockPos::new(p[0], p[1], p[2])),
                |b| self.bindings.drop_of(b).filter(|_| drops).map(|i| i.0),
            );
            let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
            for &p in &air {
                let at = BlockPos::new(p[0], p[1], p[2]);
                edits.entry(at.chunk()).or_default().push((at.local(), AIR));
            }
            arm(world, self.registry, &blown.armed, &mut edits);
            for (chunk, cells) in edits {
                world.edit_chunk(chunk, &cells, self.registry);
            }
            own.extend(air.iter().map(|&p| (p, AIR)));
            let cells = Cells {
                world,
                reg: self.registry,
            };
            physics.notify_changed_many(&cells, &air);
            physics.flood_after_blast(&cells, &air, mw_worldgen::terrain::SEA_LEVEL as i32);
            if let Some(s) = survival.filter(|_| drops) {
                let max = |item| crate::dropped::max_stack_or(s.items, item);
                for (p, item, count) in spoils.piles(max) {
                    self.drops.push(Dropped {
                        pos: BlockPos::new(p[0], p[1], p[2]),
                        items: vec![(item, count)],
                        fluids: Vec::new(),
                    });
                }
            }
        }
        // 坑一次换上，看不出区块边界。
        if any {
            self.streamer.swap_together();
        }
        any
    }
}

impl VoxelGame {
    /// 点燃这些位置上的炸药，`fuse_ms` 游戏毫秒后起爆，返回新点着的个数。
    /// 不是炸药或已经点着的位置忽略。信号电路与管理工具走这里，一次可以传上万个。
    pub fn ignite_charges(&mut self, sites: &[[i32; 3]], fuse_ms: u64) -> usize {
        let world = self.dim.streamer.world();
        let blast = &mut self.dim.physics.blast;
        blast.ignite(world, &self.registry, sites, fuse_ms)
    }

    /// 设定本维度连锁爆炸每秒往外传多少格，随存档保存。
    pub fn set_blast_speed(&mut self, cells_per_second: u16) {
        self.dim.physics.blast.state.set_speed(cells_per_second);
    }

    /// 正在烧的引信里最先到头的 `most` 根：炸药的位置和还剩几游戏毫秒。
    /// 联机时服务端不发引信进度，总是空的。
    pub fn fuses(&self, most: usize) -> Vec<(glam::IVec3, u64)> {
        let soonest = self.dim.physics.blast.state.soonest();
        soonest.take(most).map(|(p, t)| (p.into(), t)).collect()
    }

    /// 还有没有点着的炸药或没传完的冲击波。
    pub fn blast_active(&self) -> bool {
        !self.dim.physics.blast.state.is_idle()
    }
}
