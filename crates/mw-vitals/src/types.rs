//! 宿主与生命状态之间交换的小类型。

use crate::{DamageSource, VitalsConfig};

/// 玩家此刻周围的情况，由宿主按世界判断后填入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// 身体泡在熔岩里。
    pub in_lava: bool,
    /// 身体泡在水里（能灭火）。
    pub in_water: bool,
    /// 头泡在水里（消耗氧气）。
    pub head_in_water: bool,
    /// 头卡在实心方块里。
    pub head_in_solid: bool,
    /// 掉到了世界底部以下。
    pub below_void: bool,
    /// 允许自然回复。饱腹低于 18 时宿主传假。
    pub regen: bool,
    /// 满饱食且有饱和度，启用快速自然回复。
    pub fast_regen: bool,
    /// 饱食度归零，周期性触发饥饿扣血。
    pub starving: bool,
    /// 可选憋气上限覆写（毫秒）；`0` 表示沿用 `VitalsConfig::max_air_ms`。
    pub max_air_ms: u32,
}

impl Surroundings {
    /// 生效的憋气上限（毫秒）。
    pub fn effective_max_air(&self, cfg: &VitalsConfig) -> u32 {
        if self.max_air_ms > 0 {
            self.max_air_ms
        } else {
            cfg.max_air_ms
        }
    }
}

/// 一次实际生效的伤害。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub source: DamageSource,
    pub amount: u32,
    /// 这一下让玩家死了。
    pub died: bool,
}

/// 摔落高度对应的伤害点数：超过安全高度的部分向上取整。
pub fn fall_damage(cfg: &VitalsConfig, fall: f32) -> u32 {
    let over = fall - cfg.safe_fall;
    if over.is_finite() && over > 0.0 {
        over.ceil() as u32
    } else {
        0
    }
}
