//! 轨道站行程。质量等于站内方块数，时长单位为秒，货舱时刻单位为毫秒。
pub fn thrust(units: u32) -> u64 {
    u64::from(units) * 10
}
pub fn min_thrust(mass: u64) -> u64 {
    mass.div_ceil(50)
}
pub fn can_depart(mass: u64, thrust: u64) -> Result<(), u64> {
    let need = min_thrust(mass);
    if thrust < need {
        Err(need - thrust)
    } else {
        Ok(())
    }
}

/// 无推力的非空站不能起航，返回最大时长。起航前调用 can_depart 检查。
pub fn leg_seconds(mass: u64, thrust: u64) -> u64 {
    if mass == 0 {
        0
    } else if thrust == 0 {
        u64::MAX
    } else {
        mass.div_ceil(thrust).saturating_mul(30)
    }
}
pub fn leg_fuel(mass: u64) -> u64 {
    mass.div_ceil(20)
}
pub const SURFACE_TRIP_FUEL: u64 = 20;
pub fn capsule_arrival(original_ms: u64, station_arrival_ms: u64) -> u64 {
    original_ms.max(station_arrival_ms)
}
