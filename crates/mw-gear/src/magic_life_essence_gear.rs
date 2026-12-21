//! 生质装备组：谐织盔甲的标识与模块位、灌质工具的自动修复、灌质钢锭的生质成本。
//! 生质账户由宿主持有，本模块只接收毫升数。数值只取登记册说明列，纯整数。

use crate::ToolState;

/// 灌质钢工具的最大耐久。
pub const INFUSED_DURABILITY: u32 = 1_000;
/// 每次使用后修复 1 点所扣的生质毫升数。
pub const REPAIR_ML: u32 = 5;
/// 一块钢锭灌注的生质毫升数。
pub const INGOT_ML: u32 = 500;
/// 每件谐织盔甲的模块位数。
pub const MODULE_SLOTS: usize = 2;
/// 谐织盔甲部位键名。
pub const PIECES: [&str; 4] = ["helmet", "chest", "legs", "boots"];
/// 灌质工具种类键名。
pub const TOOLS: [&str; 4] = ["pickaxe", "axe", "shovel", "hoe"];
/// 谐织盔甲的档位范围，一至五级。
pub const ARMOR_TIERS: std::ops::RangeInclusive<u8> = 1..=5;
/// 灌质钢工具的档位，二、三级。
pub const TOOL_TIERS: [u8; 2] = [2, 3];

/// 账户或模块位相关的错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearError {
    /// 账户生质不足，附缺口毫升数。
    Short(u32),
    /// 模块位已满。
    SlotsFull,
}

/// 谐织盔甲标识，部位或档位非法返回 `None`。
pub fn armor_id(piece: &str, tier: u8) -> Option<String> {
    (PIECES.contains(&piece) && ARMOR_TIERS.contains(&tier))
        .then(|| format!("base:harmony_{piece}_t{tier}"))
}

/// 灌质钢工具标识，种类或档位非法返回 `None`。
pub fn infused_id(tool: &str, tier: u8) -> Option<String> {
    (TOOLS.contains(&tool) && TOOL_TIERS.contains(&tier))
        .then(|| format!("base:infused_{tool}_t{tier}"))
}

/// 一件谐织盔甲的模块位：两个，装满拒绝。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Modules {
    installed: Vec<String>,
}
impl Modules {
    /// 空模块位。
    pub fn new() -> Self {
        Self::default()
    }
    /// 装入一个模块。
    pub fn install(&mut self, module: &str) -> Result<(), GearError> {
        if self.installed.len() >= MODULE_SLOTS {
            return Err(GearError::SlotsFull);
        }
        self.installed.push(module.to_owned());
        Ok(())
    }
    /// 已装模块。
    pub fn installed(&self) -> &[String] {
        &self.installed
    }
}

/// 使用一次灌质钢工具：磨损加 `wear`；用后若没损坏、有磨损且账户够 5 毫升，
/// 扣 5 毫升修复 1 点。返回使用后是否损坏（损坏为“待修”，需灌质修复剂，不自动修）。
pub fn use_infused(tool: &mut ToolState, wear: u32, account_ml: &mut u32) -> bool {
    let broken = tool.use_once(INFUSED_DURABILITY, wear);
    if !broken && tool.wear > 0 && *account_ml >= REPAIR_ML {
        *account_ml -= REPAIR_ML;
        tool.wear -= 1;
    }
    broken
}

/// 灌注 `n` 块钢锭所需的生质毫升数。
pub fn ingot_cost_ml(n: u32) -> u32 {
    INGOT_ML.saturating_mul(n)
}

/// 从账户扣除灌注 `n` 块钢锭的生质；不足则一点不扣并返回缺口。
pub fn infuse_ingots(account_ml: &mut u32, n: u32) -> Result<(), GearError> {
    let cost = ingot_cost_ml(n);
    if *account_ml < cost {
        return Err(GearError::Short(cost - *account_ml));
    }
    *account_ml -= cost;
    Ok(())
}
