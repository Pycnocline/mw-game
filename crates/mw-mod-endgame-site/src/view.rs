//! 给站点页用的读数：宿主按坐标查一次，页面内容由上层生成。

use crate::{CatalystReading, ResolverReading, TowerReading};

/// 某个坐标上成形的终局设备的读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndgameView {
    /// 分层储能塔的核心。
    Tower(TowerReading),
    /// 解析炉的控制器。
    Resolver(ResolverReading),
    /// 催化熔炉的控制器。
    Catalyst(CatalystReading),
}
