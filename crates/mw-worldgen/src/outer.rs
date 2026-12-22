//! 外域、遗迹、浮礁与封印区的方块：只登记，生成由各区域的阶段负责。
//!
//! 名称与材质包里的条目一一对应。实体方块是 `base:<名>`，特产植物是 `base:specialty_<名>`。
//! 这里不决定它们出现在哪里，生成器只需按名称取编号：[`Outer::block`]。

use crate::palette::{solid, Adder, BlockId, Kind, Shape};
use mw_world::Registry;
use std::collections::HashMap;

/// 自发光：亮度与颜色。
type Glow = Option<(u8, [u8; 3])>;

/// 实体方块：（名称，自发光亮度与颜色）。
const SOLIDS: [(&str, Glow); 31] = [
    ("ruin_brick", None),
    ("ruin_brick_cracked", None),
    ("ruin_floor", None),
    ("ruin_pillar", None),
    ("ruin_marker", None),
    ("ruin_sealed_chest", Some((2, [245, 181, 60]))),
    ("ruin_stair", None),
    ("ruin_door_t1", Some((9, [126, 234, 240]))),
    ("ruin_door_t2", Some((10, [245, 181, 60]))),
    ("ruin_door_t3", Some((11, [166, 140, 244]))),
    ("regolith_t1", None),
    ("regolith_t2", None),
    ("regolith_t3", None),
    ("slag_rock", Some((3, [255, 154, 74]))),
    ("glassy_rock", None),
    ("vacuum_dust", None),
    ("clump_rock", None),
    ("clump_crust", None),
    ("reef_crystal_rock", None),
    ("reef_slag_rock", None),
    ("reef_tundra_soil", None),
    ("reef_bridge_plank", None),
    ("realm_ground_1", None),
    ("realm_ground_2", None),
    ("realm_ground_3", None),
    ("realm_ground_4", None),
    ("realm_ground_5", None),
    ("realm_ground_6", None),
    ("realm_seal_stone", Some((2, [166, 140, 244]))),
    ("realm_gate_frame", None),
    ("realm_gate_core", Some((5, [166, 140, 244]))),
];

/// 特产植物：（名称，自发光）。
const PLANTS: [(&str, Glow); 14] = [
    ("specialty_near_spore_bloom", None),
    ("specialty_near_rime_flower", None),
    ("specialty_far_ash_cap", None),
    ("specialty_far_slag_bloom", Some((3, [255, 154, 74]))),
    ("specialty_deep_glow_lichen", Some((4, [126, 234, 240]))),
    ("specialty_reef_crystal", None),
    ("specialty_reef_slag", Some((3, [255, 154, 74]))),
    ("specialty_reef_tundra", None),
    ("specialty_realm_1", None),
    ("specialty_realm_2", None),
    ("specialty_realm_3", None),
    ("specialty_realm_4", None),
    ("specialty_realm_5", None),
    ("specialty_realm_6", None),
];

/// 后加的方块：远外域矿床（见 `mw-voyage`）与遗迹档案柜。单独排在方块表末尾登记，不挪动已有地形编号。
const FAR: [(&str, u32); 5] = [
    ("ore_tungsten", 3000),
    // 露头是远域钻塔的井口，挖不掉，避免玩家把自己的矿点铲没。
    ("outcrop_tungsten", mw_world::UNBREAKABLE),
    ("ore_root_7", mw_world::UNBREAKABLE),
    ("ore_root_8", mw_world::UNBREAKABLE),
    ("ruin_sealed_archive", mw_world::UNBREAKABLE),
];

/// 挖掘时间（毫秒）：封印石与入口结构件不可破坏，其余按质地给一个默认值。
fn solid_ms(name: &str) -> u32 {
    match name {
        "realm_seal_stone" | "realm_gate_frame" | "realm_gate_core" => mw_world::UNBREAKABLE,
        // 宝箱只能打开，不能挖走。
        "ruin_sealed_chest" => mw_world::UNBREAKABLE,
        n if n.starts_with("ruin_door") => 4000,
        n if n.starts_with("ruin_") => 2500,
        n if n.starts_with("regolith") || n == "vacuum_dust" => 500,
        _ => 1500,
    }
}

/// 已登记的外域方块，按名称查编号。
#[derive(Clone, Debug)]
pub struct Outer {
    by_name: HashMap<&'static str, BlockId>,
}

impl Outer {
    pub(crate) fn register(reg: &mut Registry, adder: &mut Adder) -> Result<Outer, String> {
        let mut by_name = HashMap::new();
        for (name, light) in SOLIDS {
            let kind = Kind {
                light,
                break_ms: solid_ms(name),
                ..solid(0)
            };
            by_name.insert(name, adder.add(reg, name, kind)?);
        }
        for (name, light) in PLANTS {
            let kind = Kind {
                shape: Shape::Plant,
                break_ms: 100,
                sway: light.is_none(),
                light,
                top_bottom: false,
            };
            by_name.insert(name, adder.add(reg, name, kind)?);
        }
        Ok(Outer { by_name })
    }

    pub(crate) fn register_far(
        &mut self,
        reg: &mut Registry,
        adder: &mut Adder,
    ) -> Result<(), String> {
        for (name, ms) in FAR {
            let kind = Kind {
                break_ms: ms,
                ..solid(0)
            };
            self.by_name.insert(name, adder.add(reg, name, kind)?);
        }
        Ok(())
    }

    /// 按不带 `base:` 的名称取方块，例如 `"ruin_brick"`、`"specialty_realm_3"`。
    pub fn block(&self, name: &str) -> Option<BlockId> {
        self.by_name.get(name).copied()
    }

    /// 全部名称，按字典序。
    pub fn names(&self) -> Vec<&'static str> {
        let mut v: Vec<_> = self.by_name.keys().copied().collect();
        v.sort_unstable();
        v
    }
}
