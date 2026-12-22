//! 厂房部件的方块名与暂定数值。方块表里没有的名字不会进对照表。

use mw_machine::{FluidIo, Mode, Recipe};
use mw_mod_plant::{Catalog, DeviceSpec, Part, PortKind};
use mw_plant_hall::{Capability, HallType};
use mw_world::BlockRegistry;

use crate::Industry;

/// 晶圆厂终端。
const TERMINAL: &str = "base:plant_terminal_wafer";
/// 每块过滤单元的风量（暂定）。
const FILTER_AIRFLOW: u64 = 500;
/// 制芯片工时（暂定），单位毫秒。
const CHIP_MS: u64 = 8000;
/// 切片工时（暂定），单位毫秒。
const SAW_MS: u64 = 6000;
/// 每档设备每秒用电（暂定），乘以档位。
const POWER_PER_TIER: u64 = 20;
/// 每批耗蒸馏水（暂定），单位毫升。
const CHIP_WATER_ML: u32 = 100;
/// 晶圆厂开工最低洁净度。
const WAFER_CLEAN: u8 = 90;

/// 算作厂房外壳的方块：洁净壁板、通用厂房件，以及混凝土和玻璃。
const WALLS: [&str; 10] = [
    "base:cleanroom_panel",
    "base:plant_wall",
    "base:plant_roof",
    "base:plant_window_band",
    "base:plant_column",
    "base:plant_truss",
    "base:plant_siding",
    "base:plant_glass",
    "base:concrete",
    "base:glass",
];

/// 按方块名与当前物品表装配对照表。
pub(crate) fn catalog(blocks: &dyn BlockRegistry, industry: &Industry) -> Catalog {
    let mut out = Catalog {
        halls: vec![HallType {
            name: "wafer".into(),
            min_cleanliness: WAFER_CLEAN,
            needs: Vec::new(),
        }],
        ..Catalog::default()
    };
    let mut put = |name: &str, part: Part| {
        if let Some(id) = blocks.lookup(name) {
            out.parts.insert(id, part);
        }
    };
    put(TERMINAL, Part::Terminal(0));
    for wall in WALLS {
        put(wall, Part::Wall);
    }
    for door in ["cleanroom_door", "door_shutter", "door_steel"] {
        put(&format!("base:{door}"), Part::Door { open: false });
        put(&format!("base:{door}_open"), Part::Door { open: true });
    }
    for grade in 1..=3 {
        let filter = Part::Provider {
            capability: Capability::Filter(grade),
            amount: FILTER_AIRFLOW,
            shell: true,
        };
        put(&format!("base:plant_filter_t{grade}"), filter);
    }
    put("base:port_item_in", Part::Port(PortKind::In));
    put("base:port_item_out", Part::Port(PortKind::Out));
    for tier in 1..=7 {
        put(
            &format!("base:port_fluid_in_t{tier}"),
            Part::Port(PortKind::In),
        );
        put(
            &format!("base:port_energy_t{tier}"),
            Part::Port(PortKind::Power),
        );
    }
    let item = |key: &str| industry.items().id(key).map(|i| i.0);
    let water = industry.shop.fluid_id("distilled_water");
    let rod = item("rod_silicon");
    // 光刻从信息时代（5 档）起，三档设备依次做二、三、四代芯片。
    for tier in 5..=7_u32 {
        let generation = tier - 3;
        let wafer = item(&format!("wafer_g{generation}"));
        let chip = item(&format!("chip_g{generation}"));
        let (Some(rod), Some(wafer), Some(chip), Some(water)) = (rod, wafer, chip, water) else {
            continue;
        };
        let mode = |duration_ms| Mode {
            duration_ms,
            power: POWER_PER_TIER * u64::from(tier),
        };
        let recipe = |input, output, fluids, duration_ms| Recipe {
            id: generation,
            min_tier: tier as u8,
            inputs: vec![(input, 1)],
            outputs: vec![output],
            fluids,
            modes: vec![mode(duration_ms)],
        };
        let water = FluidIo {
            inputs: vec![(water, CHIP_WATER_ML)],
            ..FluidIo::default()
        };
        let devices = [
            (
                format!("wafer_saw_t{tier}"),
                recipe(rod, (wafer, 1), FluidIo::default(), SAW_MS),
                false,
            ),
            (
                format!("wafer_stepper_t{tier}"),
                recipe(wafer, (chip, 8), water, CHIP_MS),
                true,
            ),
        ];
        for (model, recipe, graded) in devices {
            let Some(block) = blocks.lookup(&format!("base:{model}")) else {
                continue;
            };
            out.parts.insert(block, Part::Device(out.devices.len()));
            out.devices.push(DeviceSpec {
                model,
                recipe,
                graded,
            });
        }
    }
    out
}
