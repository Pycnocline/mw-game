//! 光伏厂端到端：沙和焦炭进厂，光伏板出厂，中间的硅锭、硅片和电池片都留在厂里。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;

/// 留在厂里、不该从出料口出来的料。
const KEPT: [&str; 6] = [
    "silicon_brick",
    "solar_crystal_slice",
    "pv_junction",
    "pv_junction_coated",
    "pv_cell",
    "pv_cell_fine",
];

/// 搭好、净化到能开工、投料、跑完，核对设备数和成品数。
fn run(devices: &[&str], goods: &[(&str, u32)], fluids: &[(&str, u32)], made: (&str, u32)) {
    let mut hall = Hall::open(None);
    let names: Vec<_> = fluids.iter().map(|f| f.0).collect();
    let out = out(build(&mut hall, "plant_terminal_solar", &names, devices));
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let count = devices.iter().flat_map(|row| row.split('+'));
    let count = count.filter(|d| d.starts_with("pv_")).count();
    assert_eq!(view.devices as usize, count, "{view:?}");
    load(&mut hall, goods, fluids);
    hall.run(240_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(out, made.0), made.1, "{view:?}");
    for kept in KEPT {
        assert_eq!(hall.output(out, kept), 0, "{kept}");
    }
}

/// 12 沙铸 1 块锭，切 36 片；扩散 3 批（氧 300），印 3 批（银线 3）；
/// 层压 6 批，用玻璃 6、铝板 6，出 12 块一级板。
#[test]
fn sand_becomes_solar_panels() {
    let devices = [
        "pv_caster_t5+pv_saw_t5+pv_diffuser_t5+plant_control+plant_power",
        "pv_printer_t5+pv_laminator_t5+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("sand", 12),
        ("coke", 4),
        ("wire_silver", 3),
        ("glass", 6),
        ("plate_aluminum", 6),
    ];
    run(&devices, &goods, &[("oxygen", 300)], ("solar_panel_t1", 12));
}

/// 24 沙出 72 片，扩散 6 批（氧 600），镀膜 6 批（氢 1200），印 6 批（银线 12）；
/// 双玻层压 3 批，用玻璃 12、铝板 12，出 3 块三级板。
#[test]
fn coated_cells_become_third_tier_panels() {
    let devices = [
        "pv_caster_t5+pv_saw_t5+pv_diffuser_t5+pv_coater_t6+plant_control+plant_power",
        "pv_printer_t6+pv_laminator_t6+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("sand", 24),
        ("coke", 8),
        ("wire_silver", 12),
        ("glass", 12),
        ("plate_aluminum", 12),
    ];
    let fluids = [("oxygen", 600), ("hydrogen", 1200)];
    run(&devices, &goods, &fluids, ("solar_panel_t3", 3));
}
