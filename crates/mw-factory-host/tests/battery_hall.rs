//! 电池厂端到端：原料进厂，浆料、极卷、卷芯、电芯都留在厂里接着用，出来的只有二级电池组。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const IN: BlockPos = BlockPos::new(1, 2, 3);
const SOLVENT: BlockPos = BlockPos::new(1, 2, 5);
const OUT: BlockPos = BlockPos::new(1, 2, 9);

/// 八台都是占多格的整机，朝北，挨个排开。
const DEVICES: [&str; 8] = [
    "battery_mixer_t5",
    "battery_coater_t5",
    "battery_calender_t5",
    "battery_slitter_t5",
    "battery_winder_t5",
    "battery_filler_t5",
    "battery_formation_t5",
    "battery_packer_t5",
];

/// 排好设备，按占到的大小围厂房；返回排风扇和过滤单元该嵌的屋顶高度与进深。
fn build(hall: &mut Hall) -> BlockPos {
    let far = hall.line_up(&DEVICES);
    let far = BlockPos::new(48, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    hall.put(IN, "port_item_in");
    hall.put(SOLVENT, "port_fluid_in_t1");
    hall.put(OUT, "port_item_out");
    hall.put(BlockPos::new(48, 2, 7), "port_energy_t5");
    hall.put(BlockPos::new(49, 2, 7), "cable_t5");
    hall.put(BlockPos::new(50, 2, 7), "creative_source");
    // 满载用电比一路能送的多，再接一路。
    hall.put(BlockPos::new(48, 2, 11), "port_energy_t5");
    hall.put(BlockPos::new(49, 2, 11), "cable_t5");
    hall.put(BlockPos::new(50, 2, 11), "creative_source");
    hall.put(TERMINAL, "plant_terminal_battery");
    hall.flush();
    far
}

/// 一个电池组的料；备两份才够化成架上一批。
fn stock(hall: &mut Hall) {
    let goods = [
        ("powder_nickel", 4),
        ("lithium_salt", 6),
        ("graphite_powder", 4),
        ("plate_aluminum", 2),
        ("copper_plate", 2),
        ("separator_film", 16),
        ("plate_steel", 8),
    ];
    for (key, n) in goods {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, n);
        assert_eq!(hall.state.industry.with_machine(IN, load), Some(n), "{key}");
    }
    let naphtha = hall.state.industry.shop.fluid_id("naphtha").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(naphtha, 400);
    assert_eq!(
        hall.state.industry.with_machine(SOLVENT, fill),
        Some(Ok(400))
    );
}

/// 4 镍粉、2 锂盐、4 石墨粉搅 2 批成 8 浆料；涂 2 批成 4 极卷，用铝板铜板各 2；
/// 压实后切成 16 极片，夹 8 张隔膜卷 8 个芯；注液 2 批用 2 钢板、2 锂盐、400 毫升石脑油；
/// 化成架一批要 16 只，所以两份料才开得了工，最后装成 2 个电池组。
#[test]
fn raw_materials_become_battery_packs() {
    let mut hall = Hall::open(None);
    let far = build(&mut hall);
    hall.run(100);
    stock(&mut hall);
    stock(&mut hall);
    // 只有排风、没有过滤单元时洁净度不够，不开工。
    for x in 2..10 {
        hall.put(BlockPos::new(x, far.y, 2), "plant_exhaust");
    }
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(
        (view.busy, view.stall),
        (0, Some(Stall::Conditions)),
        "{view:?}"
    );

    // 过滤单元的风量要盖过整座厂房的格数。
    for x in 2..far.x {
        for z in 3..far.z {
            hall.put(BlockPos::new(x, far.y, z), "plant_filter_t1");
        }
    }
    hall.run(180_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (8, 0), "{view:?}");
    // 两份料：32 个极片对，16 只电芯，2 个电池组。
    assert_eq!(hall.output(OUT, "battery_pack_t2"), 2, "{view:?}");
    assert_eq!(hall.output(OUT, "battery_cell"), 0);
}
