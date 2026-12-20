//! 储能内容规则：阵列单元与结构外壳、储能柜与电池组、手持电池与充电槽。
//!
//! 纯整数逻辑，不读世界也不读时钟。容量与自放电取自 [`crate::array`]、
//! [`crate::cabinet`] 的预设表，这里只负责按登记 id 查找并装配。

use crate::{Array, ArrayError, Cabinet, CabinetSpec, Cell, Mu, UnitSpec, CABINETS, CELLS, UNITS};

fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

fn tier_after(id: &str, prefix: &str) -> Option<u8> {
    bare(id).strip_prefix(prefix)?.parse().ok()
}

/// 按登记 id（如 `array_cell_t5`）查阵列储能单元规格。
pub fn array_cell_spec(id: &str) -> Option<&'static UnitSpec> {
    UNITS.iter().find(|u| u.id == bare(id))
}

/// 按 `structure_shell_t<级>` 解析结构外壳等级，只接受 3、5、7。
pub fn parse_shell_id(id: &str) -> Option<u8> {
    tier_after(id, "structure_shell_t").filter(|t| matches!(t, 3 | 5 | 7))
}

/// 外壳能否装下该单元：外壳等级不低于单元的最低外壳等级。
pub fn shell_accepts(shell_tier: u8, cell_id: &str) -> bool {
    array_cell_spec(cell_id).is_some_and(|u| shell_tier >= u.min_shell)
}

/// 用指定外壳建立储能阵列（控制器），外壳 id 不合法时返回 `None`。
pub fn new_array(shell_id: &str) -> Option<Array> {
    parse_shell_id(shell_id).map(Array::new)
}

/// 按登记 id 往阵列里装一个单元；外壳等级不够时返回 [`ArrayError::ShellTooLow`]。
pub fn install_cell(array: &mut Array, cell_id: &str) -> Result<(), ArrayError> {
    let index = UNITS
        .iter()
        .position(|u| u.id == bare(cell_id))
        .ok_or(ArrayError::Broken)?;
    array.add_unit(index)
}

/// 按 `battery_t<级>` 查储能柜规格（本组为 2、3 级）。
pub fn cabinet_spec(id: &str) -> Option<CabinetSpec> {
    let tier = tier_after(id, "battery_t").filter(|t| matches!(t, 2 | 3))?;
    CABINETS.iter().find(|c| c.tier == tier).copied()
}

/// 新建一个空的储能柜。
pub fn new_cabinet(id: &str) -> Option<Cabinet> {
    cabinet_spec(id).map(Cabinet::new)
}

/// 按 `cell_t<级>` 查手持电池容量（单位）。
pub fn handheld_capacity(id: &str) -> Option<u64> {
    let tier = tier_after(id, "cell_t")?;
    CELLS.get(usize::from(tier).checked_sub(1)?).copied()
}

/// 新建一个空的手持电池。
pub fn new_handheld(id: &str) -> Option<Cell> {
    handheld_capacity(id).map(|capacity_units| Cell {
        capacity_units,
        stored_mu: 0,
    })
}

/// 充电槽：从柜内存量给手持电池充电，不经能量口，返回充入的毫单位。
pub fn charge_slot(cabinet: &mut Cabinet, cell: &mut Cell) -> Mu {
    cabinet.fill_cell(cell)
}

/// 储能柜配方部件：该级储能柜每台需要的部件 id 与个数。
pub fn pack_requirement(cabinet_tier: u8) -> Option<(&'static str, u32)> {
    match cabinet_tier {
        1 => Some(("battery_pack_t1", 4)),
        2 => Some(("battery_pack_t2", 8)),
        3 => Some(("capacitor_pack_t3", 8)),
        _ => None,
    }
}
