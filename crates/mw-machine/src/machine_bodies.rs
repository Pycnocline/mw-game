//! 哪些机器有自己的造型、占几格。造型本身在材质包里，这里只定玩法要用的格子。
//!
//! 主格在正面那一排、最底层、中间一列。尺寸是朝北时的东西、上下、南北格数，
//! 和材质包里同一台机器的造型一致（客户端的测试核对）。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};

/// 一台整机占的地方。
pub struct Hull {
    /// 方块名，不带 `base:`。
    pub block: &'static str,
    /// 朝北时的东西、上下、南北格数。
    pub size: [i32; 3],
    /// 尺寸之内空着的格子，从西、下、北角数起。
    pub gaps: &'static [[i32; 3]],
}

const fn hull(block: &'static str, size: [i32; 3], gaps: &'static [[i32; 3]]) -> Hull {
    Hull { block, size, gaps }
}

/// 有造型的机器。
pub const HULLS: &[Hull] = &[
    hull("press", [1, 1, 1], &[]),
    hull("press_t2", [1, 1, 1], &[]),
    hull("press_t3", [3, 4, 2], &[[0, 3, 0], [0, 3, 1]]),
    hull(
        "press_t4",
        [3, 3, 2],
        &[[0, 2, 0], [2, 2, 0], [0, 2, 1], [2, 2, 1]],
    ),
    hull("crusher", [1, 1, 1], &[]),
    hull("smelting_furnace_t1", [1, 1, 1], &[]),
    hull("assembler_t4", [2, 2, 2], &[]),
    hull("lathe_t3", [3, 2, 1], &[]),
    hull("steam_engine_t2", [3, 2, 2], &[]),
    hull("steel_coke_oven_t3", [5, 3, 2], &[]),
    hull("steel_blast_furnace_t3", [3, 4, 3], &[]),
    hull("steel_converter_t3", [3, 4, 2], &[]),
    // 塔在西半边，东半边是矮的出坯台，后面立着操作室。
    hull(
        "steel_strand_caster_t3",
        [5, 4, 2],
        &[
            [2, 3, 0],
            [2, 3, 1],
            [3, 2, 0],
            [3, 3, 0],
            [3, 3, 1],
            [4, 1, 0],
            [4, 2, 0],
            [4, 3, 0],
            [4, 3, 1],
        ],
    ),
    hull("steel_rolling_mill_t3", [5, 2, 2], &[]),
];

impl Hull {
    /// 主格从西、下、北角数起的位置。
    pub fn home(&self) -> [i32; 3] {
        [self.size[0] / 2, 0, 0]
    }

    /// 主格以外要占的格子，相对主格。
    pub fn cells(&self) -> Vec<[i32; 3]> {
        let [w, h, d] = self.size;
        let home = self.home();
        (0..w)
            .flat_map(|x| (0..h).flat_map(move |y| (0..d).map(move |z| [x, y, z])))
            .filter(|c| *c != home && !self.gaps.contains(c))
            .map(|c| std::array::from_fn(|i| c[i] - home[i]))
            .collect()
    }
}

/// 只登记有造型的机器，已有的跳过。服务端的规则表用它认出整机的每一格。
pub fn register_hulls(reg: &mut Registry) -> Result<(), String> {
    for hull in HULLS {
        let name = format!("base:{}", hull.block);
        if reg.lookup(&name).is_none() {
            let def = BlockDef {
                usable: true,
                ..BlockDef::solid(&name, 1)
            };
            register_machine(reg, def)?;
        }
    }
    Ok(())
}

/// 登记一台机器的方块：有造型的占好它的格子并带四个朝向，其余照普通方块登记。
pub fn register_machine(reg: &mut Registry, def: BlockDef) -> Result<BlockId, String> {
    let key = def.name.strip_prefix("base:").unwrap_or(&def.name);
    match HULLS.iter().find(|h| h.block == key) {
        Some(hull) => reg.register_body(def, &hull.cells()),
        None => reg.register(def),
    }
}
