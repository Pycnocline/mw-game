//! 魔法宿主的暂定数值，集中在这里，全部待平衡。

/// 一座存储终端最多装的元件数（暂定，待平衡）。
pub const MAX_CELLS: usize = 8;

/// 一级注谐台自带的谐罐容量（暂定，待平衡）：取普通谐罐容量。
pub const TABLE_TANK_T1: u32 = mw_magic::magic_infusion_interface::TANK_CAP_NORMAL;
/// 二级注谐台自带的谐罐容量（暂定，待平衡）：取加固谐罐容量，对应“口加管道”的更大缓冲。
pub const TABLE_TANK_T2: u32 = mw_magic::magic_infusion_interface::TANK_CAP_REINFORCED;

/// 每座祭台至多暂存的供奉物种类数（暂定，待平衡）。
pub const MAX_OFFERING_KINDS: usize = 16;
