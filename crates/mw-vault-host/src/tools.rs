//! 库网手持工具对方块做什么：染色、切割、扳手能拆哪些、罗盘找矿。单机与服务端共用。

use mw_vault::channels::{line_color, LINE_COLORS};
use mw_world::BlockPos;

/// 扳手。
pub const WRENCH: &str = "vault_tool_wrench";
/// 探针。
pub const PROBE: &str = "vault_tool_probe";
/// 切割刀。
pub const CUTTER: &str = "vault_tool_cutter";
/// 染色器。
pub const PAINTER: &str = "vault_tool_painter";
/// 共鸣矿罗盘。
pub const ORE_COMPASS: &str = "vault_tool_compass";

/// 罗盘在各轴上找多远，格。
pub const ORE_COMPASS_RADIUS: i32 = 24;

/// 晶体切割刀的循环顺序。
const CRYSTALS: [&str; 3] = [
    "base:vault_crystal_block",
    "base:vault_crystal_ribbed",
    "base:vault_crystal_chiseled",
];

/// 切一刀之后的方块名；不是晶体块返回 `None`。
pub fn recut(name: &str) -> Option<&'static str> {
    let i = CRYSTALS.iter().position(|&n| n == name)?;
    Some(CRYSTALS[(i + 1) % CRYSTALS.len()])
}

/// 线缆染一次之后的方块名和颜色名（没染色为 `none`）；不是线缆返回 `None`。
/// 按颜色表轮换，最后一种之后回到没染色。
pub fn repaint(name: &str) -> Option<(String, &'static str)> {
    let (base, color) = line_color(name)?;
    let next = usize::from(color + 1) % (LINE_COLORS.len() + 1);
    Some(match next.checked_sub(1) {
        Some(i) => (format!("{base}_{}", LINE_COLORS[i]), LINE_COLORS[i]),
        None => (base.to_owned(), "none"),
    })
}

/// 扳手能不能把这个方块整个收走。矿石不算。
pub fn wrench_removes(name: &str) -> bool {
    name.starts_with("base:vault_") && !name.starts_with("base:vault_ore")
}

/// `center` 周围最近的一处共鸣矿相对它的偏移；`is_ore` 对没载入的格子回假。
pub fn nearest_ore(center: BlockPos, is_ore: impl Fn(BlockPos) -> bool) -> Option<[i32; 3]> {
    let r = ORE_COMPASS_RADIUS;
    let mut best: Option<(i32, [i32; 3])> = None;
    for dx in -r..=r {
        for dy in -r..=r {
            for dz in -r..=r {
                let d = dx * dx + dy * dy + dz * dz;
                if best.is_none_or(|(b, _)| d < b) && is_ore(center.offset([dx, dy, dz])) {
                    best = Some((d, [dx, dy, dz]));
                }
            }
        }
    }
    best.map(|(_, o)| o)
}

/// 罗盘认的矿石方块名。
pub const ORES: [&str; 2] = ["base:vault_ore_resonite", "base:vault_ore_resonite_charged"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_cycles_back_to_unpainted() {
        let mut name = "base:vault_line_light".to_owned();
        for _ in 0..=LINE_COLORS.len() {
            name = repaint(&name).unwrap().0;
        }
        assert_eq!(name, "base:vault_line_light");
        assert_eq!(recut(CRYSTALS[2]), Some(CRYSTALS[0]));
        assert!(!wrench_removes(ORES[0]));
    }
}
