//! 哪些机器有自己的造型、占几格。造型本身在材质包里，这里只定玩法要用的格子。
//!
//! 主格在正面那一排、最底层、中间一列。尺寸是朝北时的东西、上下、南北格数，
//! 和材质包里同一台机器的造型一致（客户端的测试核对）。
//! 上百格的大件逐层画在 `data/big_hulls.txt`，由 `tools/gen_big_hulls.py` 照造型算出来。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::collections::BTreeSet;

/// 一台整机占的地方。
pub struct Hull {
    /// 方块名，不带 `base:`。
    pub block: &'static str,
    /// 朝北时的东西、上下、南北格数。
    pub size: [i32; 3],
    /// 尺寸之内空着的格子，从西、下、北角数起。
    pub gaps: &'static [[i32; 3]],
    /// 大件在 [`DRAWN`] 里的图名；有图就不看 `gaps`。
    pub drawing: Option<&'static str>,
}

/// 大件的分层图：每件一行“名字 东西 上下 南北”，再从底层起逐层画，北在上，`#` 是占着的格子。
const DRAWN: &str = include_str!("../data/big_hulls.txt");

const fn hull(block: &'static str, size: [i32; 3], gaps: &'static [[i32; 3]]) -> Hull {
    Hull {
        block,
        size,
        gaps,
        drawing: None,
    }
}

const fn drawn(block: &'static str, size: [i32; 3], drawing: &'static str) -> Hull {
    Hull {
        block,
        size,
        gaps: &[],
        drawing: Some(drawing),
    }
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
    // 叶片转过的地方都占着，立柱两侧下面两层空着，好让人和机器挨上来。
    hull(
        "wind_hub",
        [3, 5, 1],
        &[[0, 0, 0], [2, 0, 0], [0, 1, 0], [2, 1, 0]],
    ),
    hull("assembler", [1, 1, 1], &[]),
    hull("assembler_t2", [1, 1, 1], &[]),
    hull("assembler_t3", [2, 2, 2], &[]),
    hull("alloyer_t1", [1, 1, 1], &[]),
    hull("alloyer_t2", [1, 1, 1], &[]),
    hull("alloyer_t3", [2, 3, 2], &[]),
    hull("alloyer_t4", [3, 3, 3], &[]),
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
    drawn("refinery_atmos_tower_t4", [6, 16, 6], "refinery_atmos"),
    drawn("refinery_vacuum_tower_t4", [5, 13, 5], "refinery_vacuum"),
    drawn("refinery_cracker_t4", [8, 14, 8], "refinery_cracker"),
    drawn("refinery_reformer_t4", [10, 8, 6], "refinery_reformer"),
    drawn(
        "refinery_polymerizer_t4",
        [7, 11, 7],
        "refinery_polymerizer",
    ),
    drawn("refinery_flare_t4", [3, 17, 3], "refinery_flare"),
    drawn("refinery_rubber_reactor_t4", [6, 7, 6], "refinery_rubber"),
    drawn("refinery_extractor_t4", [4, 12, 4], "refinery_extractor"),
    drawn("refinery_paint_mixer_t4", [6, 6, 6], "refinery_paint"),
    hull("pump_rig_t1", [1, 1, 1], &[]),
    hull("pump_rig_t2", [1, 1, 1], &[]),
    drawn("pump_rig_t3", [3, 4, 5], "pump_rig_3"),
    drawn("press_t5", [6, 12, 23], "mill_stand"),
    drawn("mill_stand", [6, 12, 23], "mill_stand"),
    drawn("mill_furnace", [20, 9, 14], "mill_furnace"),
    drawn("mill_cooling", [12, 9, 14], "mill_cooling"),
    drawn("mill_coiler", [18, 9, 16], "mill_coiler"),
    drawn("works_blast_furnace", [22, 30, 20], "works_blast_furnace"),
    drawn("works_hot_stoves", [21, 20, 12], "works_hot_stoves"),
    drawn("works_converter", [14, 24, 12], "works_converter"),
    drawn("works_slab_caster", [40, 16, 14], "works_slab_caster"),
    drawn("works_coke_ovens", [30, 9, 10], "works_coke_ovens"),
    drawn("battery_mixer_t5", [8, 10, 8], "battery_mixer"),
    drawn("battery_coater_t5", [30, 8, 6], "battery_coater"),
    drawn("battery_calender_t5", [8, 7, 6], "battery_calender"),
    drawn("battery_slitter_t5", [8, 5, 5], "battery_slitter"),
    drawn("battery_winder_t5", [8, 5, 4], "battery_winder"),
    drawn("battery_filler_t5", [10, 6, 5], "battery_filler"),
    drawn("battery_formation_t5", [14, 10, 5], "battery_formation"),
    drawn("battery_packer_t5", [12, 6, 6], "battery_packer"),
    drawn("crystal_puller_t5", [5, 9, 5], "crystal_puller"),
    drawn("wafer_saw_t5", [6, 4, 4], "wire_saw"),
    drawn("wafer_saw_t6", [6, 4, 4], "wire_saw"),
    drawn("wafer_saw_t7", [6, 4, 4], "wire_saw"),
    drawn("wafer_cleaner_t5", [10, 4, 4], "wash_bench"),
    drawn("wafer_implanter_t5", [11, 5, 6], "implanter"),
    drawn("film_coater_t5", [6, 7, 5], "tube_furnace"),
    drawn("wafer_stepper_t5", [8, 5, 5], "exposure_machine"),
    drawn("wafer_stepper_t6", [8, 5, 5], "exposure_machine"),
    drawn("wafer_stepper_t7", [8, 5, 5], "exposure_machine"),
    drawn("wafer_etcher_t5", [8, 4, 8], "etch_cluster"),
    drawn("wafer_etcher_t6", [8, 4, 8], "etch_cluster"),
    drawn("wafer_etcher_t7", [8, 4, 8], "etch_cluster"),
    drawn("frame_stamper_t5", [6, 5, 4], "frame_stamper"),
    drawn("die_bonder_t5", [4, 4, 3], "die_bonder"),
    drawn("wire_bonder_t5", [4, 4, 3], "wire_bonder"),
    drawn("mold_press_t5", [5, 5, 4], "mold_press"),
    drawn("trim_tester_t5", [6, 4, 4], "trim_tester"),
    drawn("flip_bonder_t6", [5, 4, 3], "flip_bonder"),
    drawn("stack_bonder_t7", [5, 5, 4], "stack_bonder"),
    hull("crusher_t2", [1, 1, 1], &[]),
    hull("crusher_t3", [3, 3, 2], &[]),
    hull("crusher_t4", [4, 3, 2], &[]),
    drawn("crusher_t5", [14, 10, 9], "grinding_mill"),
    hull("lathe_t1", [1, 1, 1], &[]),
    hull("lathe_t2", [1, 1, 1], &[]),
    hull("lathe_t4", [4, 3, 2], &[]),
    drawn("lathe_t5", [9, 10, 8], "vertical_lathe"),
    hull("wire_drawer_t1", [1, 1, 1], &[]),
    hull("wire_drawer_t2", [1, 1, 1], &[]),
    hull("wire_drawer_t3", [3, 2, 2], &[]),
    hull("wire_drawer_t4", [5, 2, 2], &[]),
    drawn("wire_drawer_t5", [16, 5, 6], "wire_line"),
    hull("former_t1", [1, 1, 1], &[]),
    hull("former_t2", [1, 1, 1], &[]),
    hull("former_t3", [3, 3, 2], &[]),
    hull("former_t4", [5, 2, 2], &[]),
    drawn("former_t5", [18, 5, 6], "tube_mill"),
    hull("washer_t1", [1, 1, 1], &[]),
    hull("washer_t2", [1, 1, 1], &[]),
    hull("washer_t3", [4, 3, 2], &[]),
    hull("washer_t4", [5, 3, 2], &[]),
    hull("separator_t3", [3, 3, 2], &[]),
    hull("separator_t4", [5, 3, 2], &[]),
    drawn("separator_t5", [13, 10, 8], "ring_magnet"),
    drawn("separator_t6", [13, 10, 8], "ring_magnet"),
    hull("recycler_t2", [1, 1, 1], &[]),
    hull("recycler_t3", [4, 2, 2], &[]),
    hull("recycler_t4", [4, 3, 2], &[]),
    drawn("recycler_t5", [22, 9, 9], "recycling_line"),
    hull("mixer_t1", [1, 1, 1], &[]),
    hull("mixer_t2", [1, 1, 1], &[]),
    hull("mixer_t3", [3, 2, 2], &[]),
    hull("mixer_t4", [4, 3, 2], &[]),
    hull("centrifuge_t1", [1, 1, 1], &[]),
    hull("centrifuge_t2", [1, 1, 1], &[]),
    hull("centrifuge_t3", [3, 3, 2], &[]),
    hull("centrifuge_t4", [5, 2, 2], &[]),
    drawn("assembler_t5", [15, 6, 7], "assembly_line"),
    drawn("assembler_t6", [15, 6, 7], "assembly_line"),
    drawn("assembler_t7", [15, 6, 7], "assembly_line"),
    drawn("alloyer_t5", [9, 9, 7], "vacuum_furnace"),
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
        let map = self.drawing.map(|name| layers(name, self.size));
        let taken = |c: &[i32; 3]| match &map {
            Some(map) => map.contains(c),
            None => !self.gaps.contains(c),
        };
        (0..w)
            .flat_map(|x| (0..h).flat_map(move |y| (0..d).map(move |z| [x, y, z])))
            .filter(|c| *c != home && taken(c))
            .map(|c| std::array::from_fn(|i| c[i] - home[i]))
            .collect()
    }
}

/// 分层图里占着的格子。图由脚本生成，缺图或尺寸不符时一格也不给，测试会查出来。
fn layers(name: &str, [w, h, d]: [i32; 3]) -> BTreeSet<[i32; 3]> {
    let head = format!("{name} {w} {h} {d}");
    let rows = DRAWN.lines().skip_while(|l| *l != head).skip(1);
    let rows = rows.filter(|l| !l.is_empty()).take((h * d) as usize);
    (0..)
        .zip(rows)
        .flat_map(|(n, row)| {
            let marks = (0..).zip(row.bytes()).filter(|(_, c)| *c == b'#');
            marks.map(move |(x, _)| [x, n / d, n % d])
        })
        .collect()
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
