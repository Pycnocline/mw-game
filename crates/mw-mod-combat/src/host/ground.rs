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
