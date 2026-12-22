//! 恒星熔炉（熔星炉）蓝图：十万格级的整机。
//!
//! 造型在 `data/star_forge.txt`，由 `tools/gen_star_forge.py` 生成，不要手改。每行是一段
//! 沿 x 的连续格：`y z 起点 长度 键`，偏移相对控制器。控制器在地面平台正前方，口与控制台
//! 排在它后面一行，六个舱位（可空）再靠后一行；恒星核心悬在平台上方约 111 格。
//! 外环表皮不在蓝图里，蓝图只含它内部的支承骨架、八根辐条，和从平台通到环上的楼梯塔与登环桥。
//! 成形以后，宿主在 [`STAR_FORGE_CORE`] 处放上能走的大环。会转的斜环见
//! [`crate::star_forge_rotors`]。

use crate::{Blueprint, Cell, PortKind, Slot};
use mw_world::{BlockId, BlockRegistry};

/// 蓝图编号。
pub const STAR_FORGE_ID: &str = "base:star_forge";
/// 控制器方块名。
pub const STAR_FORGE_CONTROLLER: &str = "base:star_forge_core_controller";

const DATA: &str = include_str!("../data/star_forge.txt");

/// 一处停靠点。`at` 是脚下那格相对控制器、朝北时的偏移，随朝向旋转；`up` 是落地时哪边朝上。
pub struct Dock {
    /// 稳定 id。
    pub id: &'static str,
    /// 显示名的语言键。
    pub name_key: &'static str,
    /// 脚下偏移。
    pub at: [i32; 3],
    /// 朝上方向。
    pub up: [i32; 3],
}

/// 炉心相对控制器的偏移（控制器朝默认方向时）。
pub const STAR_FORGE_CORE: [i32; 3] = [0, 111, -50];

/// 熔星炉的停靠点。是否通电目前按整机是否成形判断。
pub const STAR_FORGE_DOCKS: &[Dock] = &[
    Dock {
        id: "base:star_forge/platform",
        name_key: "structure.dock.star_forge_platform",
        at: [0, 0, -7],
        up: [0, 1, 0],
    },
    Dock {
        id: "base:star_forge/ring_bridge",
        name_key: "structure.dock.star_forge_ring_bridge",
        at: [0, 42, -31],
        up: [0, 1, 0],
    },
];

/// 控制台、口与舱位（键以 `@` 开头的单格）相对控制器的偏移。
pub fn star_forge_parts() -> impl Iterator<Item = (&'static str, [i32; 3])> {
    DATA.lines()
        .filter_map(|line| {
            let mut f = line.split(' ');
            let mut number = || f.next()?.parse::<i32>().ok();
            let (y, z, start, len) = (number()?, number()?, number()?, number()?);
            let key = f.next()?;
            key.starts_with('@')
                .then(|| (start..start + len).map(move |x| (key, [x, y, z])))
        })
        .flatten()
}

/// 一个键允许的方块、口类型与可否空缺。
type Part = (&'static [&'static str], Option<PortKind>, bool);

fn part(key: &str) -> Option<Part> {
    use PortKind::*;
    macro_rules! block {
        ($($name:literal),+) => {
            (&[$(concat!("base:", $name)),+], None, false)
        };
    }
    macro_rules! port {
        ($kind:expr, $($name:literal),+) => {
            (&[$(concat!("base:", $name)),+], Some($kind), false)
        };
    }
    Some(match key {
        "D" => block!("deco_vault_pillar"),
        "G" => block!("deco_stellar_alloy_block"),
        "Gg" => block!("deco_stellar_alloy_grate"),
        "P" => block!("deco_star_ceramic_block"),
        "Pb" => block!("deco_star_ceramic_brick"),
        "Pr" => block!("deco_star_ceramic_pillar"),
        "Pm" => block!("deco_stellar_alloy_block"),
        "F" => block!("deco_star_forge_catwalk"),
        "L" => block!("line_casing_t5"),
        "Z" => block!("deco_vault_plinth"),
        "O" => block!("deco_stellar_alloy_block"),
        "C" => block!("deco_stellar_alloy_grate"),
        "M" => block!("deco_stellar_alloy_block"),
        "K" => block!("deco_void_glass_block"),
        "Cu" => block!("deco_stellar_alloy_grate"),
        "V" => block!("deco_void_glass_block"),
        "a" => block!("deco_star_lamp"),
        "c" => block!("deco_resolver_ring_lamp"),
        "R" => block!("fence_steel"),
        "Sl" => block!("stone_slab"),
        "h" => block!("deco_star_forge_sun_model"),
        "@core" => block!("star_forge_core"),
        "@shell" => block!("star_forge_core_shell"),
        "@socket" => block!("star_forge_module_socket"),
        "@ignitor" => block!("star_forge_ignitor"),
        "@burn_console" => block!("star_forge_burn_console"),
        "@upgrade_console" => block!("star_forge_upgrade_console"),
        "@fuel_port" => port!(Supply, "star_forge_fuel_port"),
        "@item_in" => port!(ItemIn, "star_forge_item_in"),
        "@item_out" => port!(ItemOut, "star_forge_item_out"),
        "@hot_out" => port!(ItemOut, "star_forge_hot_out"),
        "@fluid_in" => port!(FluidIn, "star_forge_fluid_in"),
        "@molten_out" => port!(FluidOut, "star_forge_molten_out"),
        "@plasma_out" => port!(FluidOut, "star_forge_plasma_out"),
        "@energy_port" => port!(
            Power,
            "star_forge_energy_port_t6",
            "star_forge_energy_port_t7"
        ),
        "@bay" => (
            &[
                "base:star_forge_smelt_bay",
                "base:star_forge_molten_bay",
                "base:star_forge_plasma_bay",
                "base:star_forge_final_bay",
            ],
            None,
            true,
        ),
        _ => return None,
    })
}

/// 一个键对应的方块名，有多种可选时取第一种。
pub(crate) fn block_name(key: &str) -> Option<&'static str> {
    part(key)?.0.first().copied()
}

/// 按方块表建蓝图；缺任何一种方块时返回 `None`，旧宿主照常运行。
pub fn star_forge_blueprint(registry: &dyn BlockRegistry) -> Option<Blueprint> {
    let mut cells = Vec::new();
    for line in DATA.lines() {
        let mut fields = line.split(' ');
        let mut number = || fields.next()?.parse::<i32>().ok();
        let (y, z, start, len) = (number()?, number()?, number()?, number()?);
        let key = fields.next()?;
        if key == "@controller" {
            continue;
        }
        let (names, port, optional) = part(key)?;
        let allowed: Vec<BlockId> = names
            .iter()
            .map(|name| registry.lookup(name))
            .collect::<Option<_>>()?;
        let slot = match port {
            Some(kind) => Slot::Port {
                kind,
                allowed,
                optional,
            },
            None => Slot::Shell { allowed, optional },
        };
        cells.extend((start..start + len).map(|x| Cell {
            at: [x, y, z],
            slot: slot.clone(),
        }));
    }
    Some(Blueprint {
        id: STAR_FORGE_ID.into(),
        controllers: vec![registry.lookup(STAR_FORGE_CONTROLLER)?],
        cells,
        telescope: None,
    })
}
