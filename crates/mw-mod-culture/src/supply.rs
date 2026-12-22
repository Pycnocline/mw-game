//! 从背包放耗材：菌种直接接种，其余进站点仓库。水由厂房管路供给，不占仓库。
use super::{CultureView, Rules};
use mw_culture::VatStall;
use mw_runtime::sites::world_link::Stocked;

/// 菌种物品名的前缀，后接菌种键。
pub(super) const STRAIN_PREFIX: &str = "strain_";
/// 由管路供给、不用放入的原料。
pub(super) const PIPED: &str = "water";
/// 页面按钮每次放入的件数。
pub const SUPPLY_BATCH: u32 = 4;
/// 可以放进仓库的固体耗材。
pub const SUPPLY_ITEMS: [&str; 6] = [
    "honey",
    "fruit_puree",
    "biomass",
    "culture_medium",
    "mutagen",
    "acclimation_temp",
];

impl CultureView {
    /// 培养罐里还没有菌种。
    pub fn needs_strain(&self) -> bool {
        self.vat_stall == Some(VatStall::NoStrain)
    }
}

impl Stocked for CultureView {
    // 产物留在站点里给实验用，不自动出货。
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
    fn accepts(&self, item: &str) -> u64 {
        if let Some(strain) = item.strip_prefix(STRAIN_PREFIX) {
            let free = self.needs_strain();
            return u64::from(free && Rules::get().is_ok_and(|r| r.strain(strain).is_ok()));
        }
        if !SUPPLY_ITEMS.contains(&item) {
            return 0;
        }
        u64::from(1_000_000u32.saturating_sub(self.stock.get(item).copied().unwrap_or(0)))
    }
}
