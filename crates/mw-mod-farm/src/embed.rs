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
