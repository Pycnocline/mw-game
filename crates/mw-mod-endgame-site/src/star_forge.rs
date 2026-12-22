//! 恒星熔炉站点（暂定接线）：整机成形后建一台 `mw-endgame` 的 `Forge`。
//!
//! - 燃料口 `star_forge_fuel_port` 里的星核燃料搬进核心；有活可干且够点火费时自动点火，燃烧档固定 1；
//! - 成形时实际装了几个熔炼舱就有几个舱，每舱一次从物品入口取至多 4×档位 块矿，
//!   [`BATCH_MS`] 后把热锭送到热锭出口；出口放不下时不开下一批；
//! - 燃料按游戏时间连续扣，与舱忙不忙无关；不成形时整台暂停，拆掉控制器状态丢弃；
//! - 熔融舱、等离子舱、终局合成舱与能量口暂不参与（配方与耗电未定）。

use crate::star_forge_clock::Forges;
use crate::star_forge_ids::StarForgeIds;
use crate::star_forge_port as port;
use crate::star_forge_row::Row;
use mw_endgame::star_forge::Bay;
use mw_machine::Factory;
use mw_structure::star_forge_blueprint::{
    star_forge_parts, STAR_FORGE_CONTROLLER, STAR_FORGE_CORE,
};
use mw_structure::Facing;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 一台成形熔炉的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StarForgeReading {
    /// 核心是否点着。
    pub lit: bool,
    /// 核心里的燃料份数。
    pub fuel: u64,
    /// 燃烧档，熄火时是上一次的档位。
    pub level: u8,
    /// 舱数。
    pub bays: usize,
    /// 在制批数。
    pub running: u64,
    /// 累计完工批数。
    pub batches: u64,
}

/// 恒星熔炉站点。
pub struct StarForgeSite {
    controller: Option<BlockId>,
    /// 熔炼、熔融、等离子三种舱的方块。
    bays: [(Option<BlockId>, Bay); 3],
    /// 口与舱位相对控制器的偏移；蓝图数据很大，装站点时解析一次。
    parts: Vec<(&'static str, [i32; 3])>,
    pub(crate) forges: Forges,
    /// 暂时不成形的熔炉的存档字节。
    pub(crate) pending: BTreeMap<BlockPos, Vec<u8>>,
}

fn offset(origin: BlockPos, facing: Facing, at: [i32; 3]) -> BlockPos {
    origin.offset(facing.rotate(at))
}

impl StarForgeSite {
    /// 把熔炉客户端装进同一座工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: StarForgeIds) -> Self {
        let forges = Forges {
            ids: std::sync::Arc::new(ids),
            ..Forges::default()
        };
        factory.plant.add_client(Box::new(forges.clone()));
        Self {
            controller: blocks.lookup(STAR_FORGE_CONTROLLER),
            bays: [
                (blocks.lookup("base:star_forge_smelt_bay"), Bay::Smelt),
                (blocks.lookup("base:star_forge_molten_bay"), Bay::Melt),
                (blocks.lookup("base:star_forge_plasma_bay"), Bay::Plasma),
            ],
            parts: star_forge_parts().collect(),
            forges,
            pending: BTreeMap::new(),
        }
    }

    /// 某台熔炉（按控制器位置）的读数。没有成形返回 `None`。
    pub fn reading(&self, controller: BlockPos) -> Option<StarForgeReading> {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&controller).map(Row::reading)
    }

    /// 点着的成形熔炉的控制器和炉心格位置，给画面特效用，联机按控制器所在区块下发。
    pub fn lit(&self) -> Vec<(BlockPos, BlockPos)> {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.iter()
            .filter(|(_, row)| row.lit())
            .map(|(&pos, row)| (pos, offset(pos, row.facing, STAR_FORGE_CORE)))
            .collect()
    }

    /// 控制器所在的区块没载入、眼下不知道成不成形的熔炉，上次见到时是不是点着的。远远看它时用。
    pub fn was_lit(&self, controller: BlockPos) -> bool {
        let mut row = Row::new(0);
        let kept = self.pending.get(&controller);
        kept.is_some_and(|bytes| row.restore(bytes).is_ok() && row.lit())
    }

    /// 成形熔炉的控制器位置和朝向，按位置排序。成形后会转的部分按它摆。
    pub fn formed(&self) -> Vec<(BlockPos, Facing)> {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.iter().map(|(&pos, row)| (pos, row.facing)).collect()
    }

    /// 在结构复检完成后更新熔炉。`controllers` 是结构跟踪器认得的全部控制器（含别的结构的），
    /// `facing` 回答某个控制器位置是否成形、朝哪边。借用跟踪器的清单，区块载入不用再扫一遍。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        controllers: impl Iterator<Item = BlockPos>,
        facing: impl Fn(BlockPos) -> Option<Facing>,
    ) {
        if events.is_empty() || self.controller.is_none() {
            return;
        }
        let removed: Vec<BlockPos> = events
            .iter()
            .filter_map(|e| match *e {
                WorldEvent::BlockChanged { pos, old, new } => {
                    (old != new && Some(old) == self.controller).then_some(pos)
                }
                _ => None,
            })
            .collect();
        let found: Vec<BlockPos> = controllers
            .filter(|&p| world.block(p) == self.controller)
            .collect();
        self.refresh(factory, world, &found, &removed, facing);
    }

    fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        found: &[BlockPos],
        removed: &[BlockPos],
        facing: impl Fn(BlockPos) -> Option<Facing>,
    ) {
        let now = factory.plant.now_ms();
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        for pos in removed {
            rows.remove(pos);
            self.pending.remove(pos);
        }
        let mut keep = BTreeSet::new();
        for &pos in found {
            let Some(dir) = facing(pos) else { continue };
            keep.insert(pos);
            let mut ports = [None; port::COUNT];
            let (mut bays, mut slot) = (Vec::new(), 0u8);
            for &(key, at) in &self.parts {
                let cell = offset(pos, dir, at);
                if let Some(at) = port::KEYS.iter().position(|&k| k == key) {
                    ports[at] = Some(cell);
                } else if key == "@bay" {
                    let block = world.block(cell);
                    if let Some(&(_, bay)) = self.bays.iter().find(|&&(b, _)| b == block) {
                        bays.push((slot, bay));
                    }
                    slot += 1;
                }
            }
            let row = rows.entry(pos).or_insert_with(|| {
                let mut row = Row::new(now);
                if let Some(kept) = self.pending.remove(&pos) {
                    if let Err(e) = row.restore(&kept) {
                        eprintln!("存档里 {pos:?} 的恒星熔炉读不出，按新建处理：{e}");
                    }
                }
                row
            });
            row.facing = dir;
            row.set_ports(ports);
            row.set_bays(&bays);
        }
        let gone: Vec<BlockPos> = rows.keys().copied().filter(|p| !keep.contains(p)).collect();
        for pos in gone {
            if let Some(row) = rows.remove(&pos) {
                self.pending.insert(pos, row.snapshot());
            }
        }
        for row in rows.values_mut() {
            row.relink(factory);
        }
    }

    /// 口机器晚于结构出现时据位置补接句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.values_mut().for_each(|row| row.relink(factory));
    }

    /// 全部熔炉的存档字节，含暂时没成形的。
    pub fn save(&self) -> Vec<u8> {
        let mut all = self.pending.clone();
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        all.extend(rows.iter().map(|(&pos, row)| (pos, row.snapshot())));
        crate::star_forge_save::encode(&all)
    }

    /// 读回 [`Self::save`] 的字节。坏存档整体拒绝，站点保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut pending = crate::star_forge_save::decode(bytes)?;
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        for (pos, row) in rows.iter_mut() {
            if let Some(kept) = pending.remove(pos) {
                row.restore(&kept)?;
            }
        }
        drop(rows);
        self.pending = pending;
        Ok(())
    }
}
