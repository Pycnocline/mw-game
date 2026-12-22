//! 宝库谜题接线：电路板用方块编号记状态，裂纹墙顶地用镐凿开。
//!
//! 规则取自 `mw_items::tools_puzzle_vaults_later`。电路谜题的状态就是方块编号：导线块转一次换一个朝向编号
//! （`_r1` 到 `_r3` 在表末尾追加），谜题灯通电换成 `_lit`，所以存档与联机不需要额外状态。
//! 板面约定：`vault_board_circuit` 标记板面西北角，6×6 的格子在它东南侧同一层，
//! 第 r 行第 c 列在 (x+1+c, y, z+1+r)。数独、序列记忆与排查的盘面放不进方块状态，见 [`site`]。

mod chisel;
mod circuit;
pub mod site;

pub(crate) use chisel::plan_chisel;
pub use chisel::{chisel, CRACKED};
pub(crate) use circuit::plan_rotate;
pub use circuit::{rotate, Rotated};

/// 谜题电路板标记块。
pub const BOARD: &str = "vault_board_circuit";
/// 电路电源块。
pub const SOURCE: &str = "vault_source";
/// 未通电的谜题灯。
pub const LAMP: &str = "vault_lamp";
/// 通电的谜题灯，末尾追加。
pub const LAMP_LIT: &str = "vault_lamp_lit";
/// 可旋转导线块的键；十字旋转后不变，没有朝向变体。
pub const WIRES: [&str; 3] = ["vault_wire_straight", "vault_wire_corner", "vault_wire_tee"];
/// 十字导线块的键。
pub const CROSS: &str = "vault_wire_cross";
/// 通电谜题灯的发光等级（待平衡）。
pub const LAMP_LIT_LIGHT: u8 = 10;

/// 导线块转 `rot` 次后的方块全名；`rot` 取模 4，0 次是占位阶段登记的原编号。
pub fn wire_name(key: &str, rot: u8) -> String {
    match rot % 4 {
        0 => format!("base:{key}"),
        r => format!("base:{key}_r{r}"),
    }
}

/// 末尾追加的谜题状态方块全名，顺序固定：先各导线的 `_r1` 到 `_r3`，最后是通电灯。
pub fn state_blocks() -> Vec<String> {
    let mut out: Vec<String> = WIRES
        .iter()
        .flat_map(|k| (1..4).map(move |r| wire_name(k, r)))
        .collect();
    out.push(format!("base:{LAMP_LIT}"));
    out
}

/// 状态方块对应的占位阶段方块全名：导线朝向变体回到原导线，通电灯回到未通电灯。
/// 拆掉状态方块掉本名物品，所以绑定物品时用它找本名。
pub fn state_base(name: &str) -> Option<String> {
    if name == format!("base:{LAMP_LIT}") {
        return Some(format!("base:{LAMP}"));
    }
    let (base, turns) = name.rsplit_once("_r")?;
    let ok = matches!(turns, "1" | "2" | "3") && WIRES.iter().any(|k| base == format!("base:{k}"));
    ok.then(|| base.to_string())
}
