//! 底图视图、区块网格与区域名。

/// 地图底图视图，按“昼、夜、等高线、洞穴”循环切换。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapView {
    /// 昼景。
    Day,
    /// 夜景。
    Night,
    /// 等高线。
    Contour,
    /// 洞穴。
    Cave,
}

impl MapView {
    /// 四种视图，按切换顺序。
    pub const ALL: [MapView; 4] = [Self::Day, Self::Night, Self::Contour, Self::Cave];

    /// 切到下一种视图，最后一种回到第一种。
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

/// 方块坐标所在的区块下标（向下取整，负坐标也正确）。`edge` 为区块边长，0 按 1 处理。
pub fn chunk_of(x: i32, z: i32, edge: i32) -> (i32, i32) {
    let e = edge.max(1);
    (x.div_euclid(e), z.div_euclid(e))
}

/// 地图视野 `[lo, hi]` 内的区块边界线坐标（`edge` 的整数倍），升序。
/// 横向、纵向各调用一次即得网格；视野反向时返回空。
pub fn grid_lines(lo: i32, hi: i32, edge: i32) -> Vec<i32> {
    let e = i64::from(edge.max(1));
    if lo > hi {
        return Vec::new();
    }
    let first = (i64::from(lo) + e - 1).div_euclid(e) * e;
    (0..)
        .map(|k| first + k * e)
        .take_while(|v| *v <= i64::from(hi))
        .map(|v| v as i32)
        .collect()
}

/// 一个命名区域：矩形范围（含边界）与档位提示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    /// 区域名。
    pub name: String,
    /// 档位提示。
    pub tier: u8,
    /// 范围 `(x0, z0, x1, z1)`，含边界。
    pub bounds: (i32, i32, i32, i32),
}

/// 地图与屏幕角落显示的区域提示：所在区域名与档位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionHint {
    /// 区域名。
    pub name: String,
    /// 档位提示。
    pub tier: u8,
}

/// 查所在区域；多个区域重叠时取靠前的，不在任何区域返回 `None`。
pub fn region_hint(regions: &[Region], x: i32, z: i32) -> Option<RegionHint> {
    regions
        .iter()
        .find(|r| {
            let (x0, z0, x1, z1) = r.bounds;
            (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
        })
        .map(|r| RegionHint {
            name: r.name.clone(),
            tier: r.tier,
        })
}
