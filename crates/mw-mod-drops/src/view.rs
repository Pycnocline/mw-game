//! 只读视图：域核对读到的全部状态。

use crate::DropsSystem;
use mw_drops::DropLocation;
use mw_runtime::action::ResKey;

/// 一堆地面物品的只读视图，物品以稳定键表示。
#[derive(Clone, Debug, PartialEq)]
pub struct DropStack {
    /// 掉落物编号。
    pub id: u64,
    /// 位置，米。
    pub pos: [f32; 3],
    /// 物品键，含完整附加数据。
    pub key: ResKey,
    /// 件数。
    pub count: u32,
    /// 剩余拾取冷却，毫秒，向上取整。
    pub delay_ms: u32,
}

/// 掉落物域的只读视图，由宿主实现。
pub trait DropsRead {
    /// 按编号查找。
    fn get(&self, id: u64) -> Option<DropStack>;
    /// 球心 `pos`、半径 `r` 米内的全部堆，按编号升序。
    fn near(&self, pos: [f32; 3], r: f32) -> Vec<DropStack>;
    /// 域修订。
    fn rev(&self) -> u64;
    /// 还能容纳的堆数，超过时会挤掉最老的一堆，所以生成前要核对。
    fn room(&self) -> u32;
    /// 物品的单堆堆叠上限，物品名未登记为 `None`。键里的附加数据不影响上限。
    fn max_stack(&self, item: &str) -> Option<u32>;
}

impl DropsSystem {
    fn stack_view(&self, d: &mw_drops::ItemDrop) -> Option<DropStack> {
        Some(DropStack {
            id: d.id,
            pos: d.pos,
            key: self.key_of(d.item, self.drops.data_of(d.id))?,
            count: d.count,
            delay_ms: (d.delay * 1000.0 - 1e-2).max(0.0).ceil() as u32,
        })
    }
    /// 仅当掉落物属于指定空间/参考系时返回只读视图，隔离相同局部坐标的不同空间。
    pub fn get_in(&self, loc: &DropLocation, id: u64) -> Option<DropStack> {
        let d = self.drops.get(id)?;
        if !self.drops.is_in(id, loc) {
            return None;
        }
        self.stack_view(d)
    }
    /// 球心 `pos`、半径 `r` 米内且属于指定空间/参考系的全部堆，按编号升序。
    pub fn near_in(&self, loc: &DropLocation, pos: [f32; 3], r: f32) -> Vec<DropStack> {
        let r2 = r * r;
        let mut out: Vec<DropStack> = self
            .drops
            .iter()
            .filter(|d| self.drops.is_in(d.id, loc))
            .filter(|d| (0..3).map(|k| (d.pos[k] - pos[k]).powi(2)).sum::<f32>() <= r2)
            .filter_map(|d| self.stack_view(d))
            .collect();
        out.sort_by_key(|s| s.id);
        out
    }
}

impl DropsRead for DropsSystem {
    fn get(&self, id: u64) -> Option<DropStack> {
        self.stack_view(self.drops.get(id)?)
    }

    fn near(&self, pos: [f32; 3], r: f32) -> Vec<DropStack> {
        self.near_in(&DropLocation::overworld(), pos, r)
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn room(&self) -> u32 {
        self.drops.params.cap.saturating_sub(self.drops.len()) as u32
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        let r = self.items.as_ref()?;
        Some(r.max_stack(r.id(item)?))
    }
}
