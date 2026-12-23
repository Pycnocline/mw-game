//! 进程内宿主的直接驱动入口。单机客户端不经运行时调度，自己按游戏时间推进和下命令。
use crate::{field::Bed, FarmSystem, Harvest, Pos};
use mw_crops::{Plot, Soil};

impl FarmSystem {
    /// 已结算到的游戏毫秒。
    pub fn now(&self) -> u64 {
        self.now
    }
    /// 推进到 `now`，早于已结算时刻时按已结算时刻处理。返回温室自动入仓的摘要。
    pub fn advance(&mut self, now: u64) -> Vec<Harvest> {
        self.settle(now.max(self.now))
    }
    /// 仅推进 `active` 内的露天田地与双杆架；范围外把生长/检查时刻后移 `dt_ms` 以保留进度。
    pub fn advance_in(
        &mut self,
        now: u64,
        dt_ms: u64,
        active: &dyn Fn(Pos) -> bool,
    ) -> Vec<Harvest> {
        self.settle_in(now.max(self.now), dt_ms, Some(active))
    }
    /// 先推进到 `now`，再执行一条文本命令并重新结算。失败时状态不变。
    pub fn run(&mut self, now: u64, line: &str) -> Result<(), String> {
        let mut draft = self.clone();
        draft.settle(now.max(draft.now));
        draft.apply(&line.split_ascii_whitespace().collect::<Vec<_>>())?;
        draft.settle(draft.now);
        *self = draft;
        Ok(())
    }
    /// 收养一块已有进度的作物，用于从旧存档导入。位置必须空闲。
    pub fn adopt(&mut self, pos: Pos, plot: Plot, soil: Soil) -> Result<(), String> {
        if self.crops.defs.get(plot.crop() as usize).is_none() {
            return Err("未知农作物编号".into());
        }
        self.empty(pos)?;
        if self.tilled.contains_key(&pos) {
            return Err("农田已占用".into());
        }
        let (crop, traits) = (plot.crop(), plot.traits());
        self.plots.insert(
            pos,
            Bed {
                plot,
                soil,
                crop,
                traits,
                below: None,
            },
        );
        Ok(())
    }
    /// 收养一块已开垦但未种植的耕地，用于从旧存档导入。位置必须空闲。
    pub fn adopt_tilled(&mut self, pos: Pos, soil: Soil) -> Result<(), String> {
        self.empty(pos)?;
        if self.tilled.insert(pos, soil).is_some() {
            return Err("农田已占用".into());
        }
        Ok(())
    }
}

/// 一块耕地的只读视图：已开垦未种植时 `state` 为 `None`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellView {
    /// 土壤养分。
    pub nutrient: u32,
    /// 植株状态。
    pub state: Option<mw_crops::PlotState>,
    /// 最近已经开始的生长阶段，无植株时为 0。
    pub stage: u8,
}

impl FarmSystem {
    /// 该位置的耕地视图，不推进时间。
    pub fn cell_at(&self, pos: Pos) -> Option<CellView> {
        if let Some(bed) = self.plots.get(&pos) {
            return Some(CellView {
                nutrient: bed.soil.nutrient,
                state: Some(bed.plot.state()),
                stage: bed.plot.started_stage(),
            });
        }
        self.tilled.get(&pos).map(|soil| CellView {
            nutrient: soil.nutrient,
            state: None,
            stage: 0,
        })
    }
    /// 全部耕地位置：先种植的，再空耕地。
    pub fn cells(&self) -> Vec<Pos> {
        self.plots
            .keys()
            .chain(self.tilled.keys())
            .copied()
            .collect()
    }
    /// 全部植株的位置与已开始的阶段。
    pub fn stages(&self) -> Vec<(Pos, u8)> {
        self.plots
            .iter()
            .map(|(&pos, bed)| (pos, bed.plot.started_stage()))
            .collect()
    }
    /// 该位置作物的标识，如 `base:crop_wheat`。
    pub fn crop_id_at(&self, pos: Pos) -> Option<String> {
        let bed = self.plots.get(&pos)?;
        let def = &self.crops.defs[usize::from(bed.crop)];
        Some(format!("base:crop_{}", def.id))
    }
    /// 该位置作物的性状。
    pub fn traits_at(&self, pos: Pos) -> Option<mw_crops::Traits> {
        self.plots.get(&pos).map(|bed| bed.traits)
    }
    /// 收获仓里某物品的数量。
    pub fn output(&self, key: &str) -> u64 {
        self.outputs.get(key).copied().unwrap_or(0)
    }
}
