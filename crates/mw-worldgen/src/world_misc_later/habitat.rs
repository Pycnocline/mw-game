//! 屏蔽场发生器与立柱、环境读数仪、面罩灯。

/// 屏蔽场基础半径（格）：三、四级为 8、16；其他档位返回 `None`。
pub const fn shield_radius(tier: u8) -> Option<u32> {
    match tier {
        3 => Some(8),
        4 => Some(16),
        _ => None,
    }
}
/// 每根立柱向外扩的格数。
pub const PYLON_EXTEND: u32 = 2;
/// 立柱最多根数。
pub const PYLON_MAX: u32 = 4;

/// 含立柱的有效半径：超过 4 根按 4 根算。
pub fn effective_radius(tier: u8, pylons: u32) -> Option<u32> {
    shield_radius(tier).map(|r| r + PYLON_EXTEND * pylons.min(PYLON_MAX))
}

/// 屏蔽场抵消的辐照等级：三级 1，四级 2；断电时为 0。
pub const fn shield_cancels(tier: u8, powered: bool) -> u8 {
    if !powered {
        return 0;
    }
    match tier {
        3 => 1,
        4 => 2,
        _ => 0,
    }
}

/// 露天范围内（水平距离平方不超过半径平方）的辐照等级：抵消后不低于 0。
pub fn irradiation_at(level: u8, tier: u8, powered: bool, pylons: u32, dist_sq: u64) -> u8 {
    let Some(r) = effective_radius(tier, pylons) else {
        return level;
    };
    if dist_sq <= u64::from(r) * u64::from(r) {
        level.saturating_sub(shield_cancels(tier, true) * u8::from(powered))
    } else {
        level
    }
}

/// 环境读数仪显示：温度带、气压、辐照，并给出当前装备的未防护等级（环境等级减防护等级，不低于 0）。
pub fn unprotected(env_level: u8, suit_level: u8) -> u8 {
    env_level.saturating_sub(suit_level)
}

/// 面罩灯是否占用防护额度：不占。
pub const HEADLAMP_USES_QUOTA: bool = false;
/// 面罩灯只在无光照环境里点亮。
pub const fn headlamp_on(equipped: bool, ambient_dark: bool) -> bool {
    equipped && ambient_dark
}
