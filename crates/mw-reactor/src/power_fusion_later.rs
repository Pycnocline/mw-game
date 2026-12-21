//! 聚变后期内容：约束磁体、超导线圈、等离子涡轮外壳的等级规则。
//!
//! 说明列只给出等级与“磁体由同级超导线圈制成”，没有给出数量、耗时与吞吐，
//! 所以这里只实现等级配对与环体校验；缺口见分片 README 的“待设计”。纯整数逻辑。

use crate::power_fusion::{ring, RingSpec};

fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

fn tier_of(id: &str, prefix: &str) -> Option<u8> {
    bare(id).strip_prefix(prefix)?.parse().ok()
}

/// 约束磁体的能级范围（一至三代对应 5 至 7）。
pub const MAGNET_TIERS: [u8; 3] = [5, 6, 7];
/// 等离子涡轮外壳的能级。
pub const TURBINE_CASING_TIER: u8 = 5;

/// 解析 `fusion_magnet_t<级>`，只接受 5、6、7。
pub fn magnet_tier(id: &str) -> Option<u8> {
    tier_of(id, "fusion_magnet_t").filter(|t| MAGNET_TIERS.contains(t))
}

/// 解析 `superconductor_coil_t<级>`，只接受 5、6、7。
pub fn coil_tier(id: &str) -> Option<u8> {
    tier_of(id, "superconductor_coil_t").filter(|t| MAGNET_TIERS.contains(t))
}

/// 解析 `plasma_turbine_casing_t<级>`，目前只有 5 级。
pub fn turbine_casing_tier(id: &str) -> Option<u8> {
    tier_of(id, "plasma_turbine_casing_t").filter(|t| *t == TURBINE_CASING_TIER)
}

/// 某级磁体合成所需线圈的登记 id（同级线圈）。
pub fn coil_id_for_magnet(magnet_tier: u8) -> Option<&'static str> {
    match magnet_tier {
        5 => Some("base:superconductor_coil_t5"),
        6 => Some("base:superconductor_coil_t6"),
        7 => Some("base:superconductor_coil_t7"),
        _ => None,
    }
}

/// 某一代聚变环对应的约束磁体登记 id；`ring_id` 为环控制器 id。
pub fn magnet_id_for_ring(ring_id: &str) -> Option<&'static str> {
    match ring(ring_id)?.tier {
        5 => Some("base:fusion_magnet_t5"),
        6 => Some("base:fusion_magnet_t6"),
        7 => Some("base:fusion_magnet_t7"),
        _ => None,
    }
}

/// 环体磁体校验失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MagnetError {
    /// 环上没有任何磁体。
    NoMagnets,
    /// 出现不是约束磁体的 id。
    NotAMagnet(String),
    /// 磁体级别与环控制器不一致，给出该磁体的级别。
    WrongTier(u8),
}

/// 校验一圈磁体是否与聚变环同级：不能为空、必须全是约束磁体、级别都等于环的能级。
pub fn check_ring_magnets(spec: RingSpec, magnets: &[&str]) -> Result<(), MagnetError> {
    if magnets.is_empty() {
        return Err(MagnetError::NoMagnets);
    }
    for id in magnets {
        match magnet_tier(id) {
            None => return Err(MagnetError::NotAMagnet((*id).to_owned())),
            Some(t) if t != spec.tier => return Err(MagnetError::WrongTier(t)),
            Some(_) => {}
        }
    }
    Ok(())
}

/// 涡轮外壳与涡轮控制器是否同级（涡轮控制器目前为 5 级）。
pub fn casing_fits_turbine(casing_id: &str, turbine_tier: u8) -> bool {
    turbine_casing_tier(casing_id) == Some(turbine_tier)
}
