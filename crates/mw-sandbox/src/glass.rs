//! 成套的建筑玻璃：透明和八种颜色，各有整块和薄板，再分有缝与无缝。
//!
//! 有缝和无缝只是边框画法不同，由资源包的 `joins` 决定；这里两种都登记成独立方块。

use mw_world::Registry;

use crate::construction::{boxed, solid, COLORS};

/// 薄板没连上邻块时的立柱；朝邻块伸出的部分由资源包和服务端的连接表给出。
const POST: [[[u8; 3]; 2]; 1] = [[[14, 0, 14], [18, 32, 18]]];

/// 透明有缝玻璃 `base:glass` 在基础建材里登记，这里补齐其余三十五种。
pub(crate) fn register(reg: &mut Registry) -> Result<(), String> {
    for (kind, pane) in [
        ("glass", false),
        ("sheet_glass", false),
        ("glass_pane", true),
        ("sheet_glass_pane", true),
    ] {
        for color in std::iter::once("").chain(COLORS) {
            let name = match color {
                "" if kind == "glass" => continue,
                "" => format!("base:{kind}"),
                _ => format!("base:{kind}_{color}"),
            };
            let mut def = solid(reg, &name, None)?;
            def.opaque = false;
            if pane {
                boxed(reg, &mut def, &POST);
            }
            reg.register(def)?;
        }
    }
    Ok(())
}
