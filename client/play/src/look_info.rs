//! 准星信息：看着一个方块时给界面的几行字。
//!
//! 只读，不推进任何结算。第一行名称，第二行挖掘需要的时间，机器再加一行状态；
//! 潜行时机器多给进度。非机器不会因为注视而有任何变化。

use crate::game::VoxelGame;
use mw_items::ItemId;
use mw_machine::{Block, MachineView, Status};
use mw_player::Hit;
use mw_power::{TermStatus, Wait};
use mw_world::{BlockPos, BlockRegistry};

/// 要显示的几行字，第一行是标题。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookInfo {
    pub lines: Vec<String>,
}

impl VoxelGame {
    /// 准星指着的方块的信息；没有目标或区块没加载返回 `None`。
    /// `sneak` 为真时机器多给进度。只读，不影响任何结算。
    pub fn look_info(&mut self, hit: Option<Hit>, sneak: bool) -> Option<LookInfo> {
        let hit = hit?;
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let block = self.block(pos)?;
        let (block_name, break_ms) = {
            let def = self.registry().def(block)?;
            (def.name.clone(), def.break_ms)
        };
        let item = self.bindings().item_of(block);
        let machine = self.industry.with_machine(pos, |m| {
            (m.status(), if sneak { progress_line(&*m) } else { None })
        });
        let items = self.industry.items();
        let name = item.map_or_else(|| block_name, |i| items.get(i).name.clone());
        let mut lines = vec![name, mining_line(break_ms)];
        if let Some((status, progress)) = machine {
            let item_name = |i: u32| items.get(ItemId(i)).name.clone();
            lines.push(status_line(status, &item_name));
            lines.extend(progress);
        }
        Some(LookInfo { lines })
    }
}

/// 挖掘需要的时间，毫秒数换成“x.x 秒”。0 为一下就破。
pub(crate) fn mining_line(break_ms: u32) -> String {
    match break_ms {
        mw_world::UNBREAKABLE => "无法破坏".into(),
        0 => "瞬间破坏".into(),
        ms => format!("挖掘 {:.1} 秒", ms as f32 / 1000.0),
    }
}

/// 机器状态的一行字。`item` 把物品编号换成名字。
pub(crate) fn status_line(status: Status, item: &dyn Fn(u32) -> String) -> String {
    match status {
        Status::Running => "运行中".into(),
        Status::Paused(w) => format!("暂停：{}", wait_text(w)),
        Status::Idle(b) => format!("空闲：{}", block_text(b, item)),
    }
}

/// 潜行时多给的一行：最靠前的批次进度。
pub(crate) fn progress_line(view: &dyn MachineView) -> Option<String> {
    let b = view.batches().into_iter().next()?;
    Some(format!("进度 {} / {} 毫秒", b.progress_ms, b.duration_ms))
}

fn wait_text(w: Wait) -> &'static str {
    match w {
        Wait::None => "等待",
        Wait::Status(TermStatus::Overvoltage) => "过压隔离",
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => "电压等级不符",
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => "没有供电",
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => "电力不足",
        Wait::PortLimit => "接口功率不足",
        Wait::Link(_) => "线路过载",
    }
}

fn block_text(b: Block, item: &dyn Fn(u32) -> String) -> String {
    match b {
        Block::NoOrder => "没有订单".into(),
        Block::TierTooLow => "机器等级太低".into(),
        Block::MissingInput(i) => format!("缺少 {}", item(i)),
        Block::OutputFull(i) => format!("{} 输出满了", item(i)),
        Block::SlotsBusy => "工位都在忙".into(),
        Block::MissingFluid(_) => "缺少流体".into(),
        Block::FluidFull(_) => "流体槽满了".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_time_reads_naturally() {
        assert_eq!(mining_line(0), "瞬间破坏");
        assert_eq!(mining_line(1500), "挖掘 1.5 秒");
        assert_eq!(mining_line(mw_world::UNBREAKABLE), "无法破坏");
    }
}
