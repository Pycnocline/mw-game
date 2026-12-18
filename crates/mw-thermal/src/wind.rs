use crate::{bounded, Cu, Units, Wind};
pub fn wind_output_cu(rated: Units, centre_above_sea: i32, solid_in_sphere: u32, w: Wind) -> Cu {
    let height = (400 + 20 * i64::from(centre_above_sea)).clamp(0, 1200) as u128;
    let clear = u128::from(100 - solid_in_sphere.min(100)) * 10;
    let factor = match w {
        Wind::Calm => 600,
        Wind::Normal => 1000,
        Wind::Gale => 1400,
    };
    bounded(u128::from(rated) * (height * clear * factor).min(1_250_000_000) / 10_000_000)
}
