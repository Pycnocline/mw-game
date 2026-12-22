//! 区域建造器的宿主无关接线：单机与服务端各给一个世界读写，背包、能量与撤销记录在这里。
//!
//! 规则在 `mw-gear`，账本与撤销在 `mw-mod-gear`。能量取自背包里的手持电池（满电池用掉后
//! 变成同级空电池），一次没用完的电量记在建造器里，下次先用。数值待平衡。

mod journal;
mod pack;

use mw_items::{ItemId, ItemRegistry, PlayerInv};
use mw_mod_gear::host::{AreaHost, AreaOp, AreaRun, Cell};
use mw_mod_gear::GearSystem;
use mw_runtime::System;
use mw_world::{BlockId, AIR};
use pack::Host;

pub use mw_mod_gear::host::{AreaReport, AreaStop};

/// 存档域名。
pub const AREA_DOMAIN: &str = "area_builder";

/// 建造器读写世界所需的最小接口。
pub trait AreaWorld {
    /// 一格的方块；区块没加载返回 `None`。
    fn block(&self, cell: Cell) -> Option<BlockId>;
    /// 改一格。调用前已读到过该格。
    fn set(&mut self, cell: Cell, block: BlockId);
    /// 建造器可以搬动的格返回它对应的物品；机器、容器、液体、多格方块等返回 `None`。
    fn movable(&self, cell: Cell, block: BlockId) -> Option<ItemId>;
    /// 可以用建造器整片放置的方块返回它对应的物品。
    fn placeable(&self, block: BlockId) -> Option<ItemId>;
    /// 物品放下去是哪个方块。
    fn block_of(&self, item: ItemId) -> Option<BlockId>;
}

/// 玩家要做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaJob {
    /// 在空气格放置指定物品对应的方块。
    Fill(ItemId),
    /// 把非空气格换成指定物品对应的方块。
    Replace(ItemId),
    /// 收回区域里的方块。
    Clear,
}

/// 没能开工的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AreaError {
    /// 上一次作业的工时还没走完，单位毫秒。
    Busy(u64),
    /// 区域超过该型号的边长上限。
    TooBig(u32),
    /// 手里的物品不能整片放置。
    BadBlock,
    /// 区域里有建造器不能搬动的格，给出格数。
    Fixed(u64),
    /// 区域含未加载的区块。
    Unloaded,
    /// 其余规则层报错。
    Rule(String),
}

/// 一台手持建造器的账本：撤销记录、剩余电量与下次可用时间。
#[derive(Default)]
pub struct AreaTool {
    gear: GearSystem,
    charge: u64,
    ready_ms: u64,
}

/// 物品键是不是区域建造器，返回型号 1 到 3。
pub fn builder_tier(key: &str) -> Option<u8> {
    match key {
        "area_builder_l1" => Some(1),
        "area_builder_l2" => Some(2),
        "area_builder_l3" => Some(3),
        _ => None,
    }
}

impl AreaTool {
    /// 建造器里还剩的电量。
    pub fn charge(&self) -> u64 {
        self.charge
    }

    /// 没有任何可存的东西。
    pub fn is_empty(&self) -> bool {
        self.charge == 0 && self.gear.snapshot().later.area.undo_depth == 0
    }

    /// 存档字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.charge.to_le_bytes().to_vec();
        out.extend(self.gear.save());
        out
    }

    /// 读回 [`Self::encode`] 的结果。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (head, rest) = bytes.split_first_chunk::<8>().ok_or("建造器记录过短")?;
        let blank = GearSystem::empty();
        Ok(Self {
            gear: blank.restore(blank.version(), rest)?,
            charge: u64::from_le_bytes(*head),
            ready_ms: 0,
        })
    }

    fn ensure(&mut self, tier: u8, now_ms: u64) -> Result<(u32, u32), String> {
        let id = u32::from(tier);
        let known = |g: &GearSystem| {
            let area = g.snapshot().later.area;
            area.builders
                .iter()
                .find(|b| b.id == id)
                .map(|b| b.edge_limit)
        };
        if let Some(edge) = known(&self.gear) {
            return Ok((id, edge));
        }
        let cmd = format!("area_build {id} l{tier}");
        self.gear.command(now_ms, cmd.as_bytes())?;
        Ok((id, known(&self.gear).ok_or("建造器未登记")?))
    }

    /// 执行一次区域作业。`now_ms` 是游戏时间；`free` 为创造模式，不耗料不耗电。
    ///
    /// 出错时世界与背包都不变。
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        tier: u8,
        job: AreaJob,
        corners: [Cell; 2],
        now_ms: u64,
        free: bool,
        world: &mut dyn AreaWorld,
        inv: &mut PlayerInv,
        items: &ItemRegistry,
    ) -> Result<AreaReport, AreaError> {
        if now_ms < self.ready_ms {
            return Err(AreaError::Busy(self.ready_ms - now_ms));
        }
        let (id, edge) = self.ensure(tier, now_ms).map_err(AreaError::Rule)?;
        let [a, b] = corners;
        if (0..3).any(|i| a[i].abs_diff(b[i]) >= edge) {
            return Err(AreaError::TooBig(edge));
        }
        let (op, block) = match job {
            AreaJob::Clear => (AreaOp::Clear, AIR),
            AreaJob::Fill(item) | AreaJob::Replace(item) => {
                let block = world
                    .block_of(item)
                    .filter(|&b| world.placeable(b) == Some(item));
                let op = match job {
                    AreaJob::Fill(_) => AreaOp::Fill,
                    _ => AreaOp::Replace,
                };
                (op, block.ok_or(AreaError::BadBlock)?)
            }
        };
        let volume: u64 = (0..3).map(|i| u64::from(a[i].abs_diff(b[i])) + 1).product();
        let mut fixed = 0;
        for x in a[0].min(b[0])..=a[0].max(b[0]) {
            for y in a[1].min(b[1])..=a[1].max(b[1]) {
                for z in a[2].min(b[2])..=a[2].max(b[2]) {
                    let cell = [x, y, z];
                    let old = world.block(cell).ok_or(AreaError::Unloaded)?;
                    let touched = op != AreaOp::Fill && old != AIR && old != block;
                    if touched && world.movable(cell, old).is_none() {
                        fixed += 1;
                    }
                }
            }
        }
        if fixed > 0 {
            return Err(AreaError::Fixed(fixed));
        }
        // 型号的每秒块数足够长地跑完整个区域；耗时记为冷却。
        let req = AreaRun {
            id,
            op,
            corners: Some(corners),
            block: block.0,
            budget_ms: volume * 1000,
        };
        let mut host = Host::new(world, inv, items, &mut self.charge, free);
        let report = self
            .gear
            .area_run(&req, &mut host)
            .map_err(AreaError::Rule)?;
        if !free {
            self.ready_ms = now_ms + report.elapsed_ms;
        }
        Ok(report)
    }

    /// 撤销最近一次作业，返回还原的格数。耗掉的电不退。
    pub fn undo(
        &mut self,
        free: bool,
        world: &mut dyn AreaWorld,
        inv: &mut PlayerInv,
        items: &ItemRegistry,
    ) -> Result<u32, String> {
        let mut host = Host::new(world, inv, items, &mut self.charge, free);
        self.gear.area_undo(&mut host as &mut dyn AreaHost)
    }
}

#[cfg(test)]
mod tests;
