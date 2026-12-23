//! 天气在某一处落下什么：干燥地区不下，寒冷地区和高处下雪，其余下雨。

use mw_coord::Coord;

/// 按方块位置查降水种类（已计入高山降雪），由宿主提供给发电与站点。
pub type PrecipitationAt = std::sync::Arc<dyn Fn(crate::BlockPos) -> Precipitation + Send + Sync>;

/// 地面高过这个高度时，本该下雨的地方改下雪。
pub const SNOW_LINE_Y: Coord = 116;

/// 降水种类。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Precipitation {
    /// 下雨。
    #[default]
    Rain,
    /// 下雪。
    Snow,
    /// 天会阴，但什么都不落。
    None,
}

impl Precipitation {
    /// 把地区的降水种类换算到离地高度 `ground_y` 处。
    #[must_use]
    pub fn at_height(self, ground_y: Coord) -> Self {
        match self {
            Self::Rain if ground_y >= SNOW_LINE_Y => Self::Snow,
            kind => kind,
        }
    }
}
