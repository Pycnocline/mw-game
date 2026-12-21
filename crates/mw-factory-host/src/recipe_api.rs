//! 机器配方的公开接口：窗口与自动化（例如物品网络）共用同一入口。
//!
//! 机器配方分三层：默认（放什么料按该料的默认配方加工，不用选）、手动（窗口选中后锁定）、
//! 自动化（外部系统按同一接口给机器下发配方）。联机时下发走 `mw_mod_factory` 的
//! `Kind::Choose`（`recipe:<编号>` / `recipe:auto`），核对与落地最终都调到这里的 [`Industry::set_machine_recipe`]；
//! 锁定的配方随机器存档，读档后不变。

use crate::industry::Industry;
use mw_world::BlockPos;

impl Industry {
    /// 给 `pos` 处的机器下发配方：`Some(编号)` 锁定该配方，`None` 回到按料自动（默认配方）。
    /// 下发会取消尚未开工的订单，已在做的批次不受影响。该位置没有机器、或机器做不了这条配方时拒绝。
    pub fn set_machine_recipe(&mut self, pos: BlockPos, recipe: Option<u32>) -> Result<(), String> {
        self.shop
            .set_recipe_choice(pos, recipe)
            .map_err(str::to_owned)
    }

    /// 机器当前锁定的配方；自动模式或该位置没有机器为 `None`。
    pub fn machine_recipe(&self, pos: BlockPos) -> Option<u32> {
        self.read_machine(pos, |m| m.recipe_choice()).flatten()
    }

    /// 机器可下发的全部配方编号，按配方表顺序；没有机器为空。
    pub fn machine_recipe_options(&self, pos: BlockPos) -> Vec<u32> {
        self.shop.recipes_at(pos).iter().map(|r| r.id).collect()
    }

    /// 自动模式下放进物品 `item`（登记键，可带 `base:`）会做的默认配方编号；不能加工该料为 `None`。
    pub fn default_recipe(&self, pos: BlockPos, item: &str) -> Option<u32> {
        let id = self
            .items()
            .id(item.strip_prefix("base:").unwrap_or(item))?;
        self.shop.default_recipe_at(pos, id.0)
    }
}
