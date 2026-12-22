//! 宿主给出的地面读数：规则库不认识具体世界，只问某格是否固体、液体与光照。

/// 一格的通行属性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// 是否固体。
    pub solid: bool,
    /// 是否液体。
    pub liquid: bool,
}

/// 宿主的地面读数。
pub trait Ground {
    /// 一格的属性；所在区块未加载时为 `None`。
    fn cell(&self, pos: [i32; 3]) -> Option<Cell>;
    /// 一格的有效光照（天光已扣天气，与方块光取大），范围 0 到 15。
    fn light(&self, pos: [i32; 3]) -> u8;
    /// 脚位是否在天然洞穴里（天光照不到，脚下和头顶都是原生岩石）。默认不是。
    fn cavern(&self, _feet: [i32; 3]) -> bool {
        false
    }
}

fn passable(g: &dyn Ground, p: [i32; 3]) -> bool {
    g.cell(p).is_some_and(|c| !c.solid && !c.liquid)
}

/// 在 `x`、`z` 这一列里，从 `top_y` 往下找最多 `depth` 格，返回第一处可站立的脚位：
/// 脚下是固体且非液体，脚和头所在的两格都已加载且可通行。找不到（含未加载）返回 `None`。
pub fn standable_feet(g: &dyn Ground, x: i32, z: i32, top_y: i32, depth: i32) -> Option<[i32; 3]> {
    (0..=depth).map(|d| top_y - d).find_map(|y| {
        let floor = g.cell([x, y - 1, z])?;
        let ok =
            floor.solid && !floor.liquid && passable(g, [x, y, z]) && passable(g, [x, y + 1, z]);
        ok.then_some([x, y, z])
    })
}

/// 脚位 `feet` 头顶是否露天：头上方 `height` 格内没有固体或液体（未加载的格不当作遮挡）。
/// 刷怪用它认出地表落点；头顶被遮住的空腔另由 [`Ground::cavern`] 判定。
pub fn open_above(g: &dyn Ground, feet: [i32; 3], height: i32) -> bool {
    (2..2 + height).all(|dy| {
        g.cell([feet[0], feet[1] + dy, feet[2]])
            .is_none_or(|c| !c.solid && !c.liquid)
    })
}

/// 夜里敌怪判暗用的天光扣减：露天天光降到 3，不超过刷怪的亮度上限。
pub const NIGHT_SKY_PENALTY: u8 = 12;

/// 刷怪读天光时用的扣减：取天气扣减与夜间扣减的较大者。
/// 没有它，露天地表永远是亮的，怪只会在洞里刷。
pub fn sky_penalty(weather_penalty: u8, is_night: bool) -> u8 {
    if is_night {
        weather_penalty.max(NIGHT_SKY_PENALTY)
    } else {
        weather_penalty
    }
}

/// 两点（毫米）之间的视线是否畅通：沿线每 500 毫米取一格，遇到固体就算被挡。
/// 未加载的格不当作遮挡，端点所在的格也不查（脚和眼睛可以贴着墙）。
pub fn line_clear(g: &dyn Ground, from_mm: [i64; 3], to_mm: [i64; 3]) -> bool {
    let d = [0, 1, 2].map(|k| (to_mm[k] - from_mm[k]) as f64);
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let steps = (len / 500.0).ceil() as i64;
    let cell_of = |p: [f64; 3]| p.map(|v| (v / 1_000.0).floor() as i32);
    let (first, last) = (
        cell_of(from_mm.map(|v| v as f64)),
        cell_of(to_mm.map(|v| v as f64)),
    );
    (1..steps).all(|i| {
        let t = i as f64 / steps as f64;
        let c = cell_of([0, 1, 2].map(|k| from_mm[k] as f64 + d[k] * t));
        c == first || c == last || g.cell(c).is_none_or(|cell| !cell.solid)
    })
}
