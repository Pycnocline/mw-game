//! 铜冶炼厂的设备与中间料：方块、物品和配方（数量全部暂定）。工序归厂房那一侧。
//!
//! 每台设备是产线上的一个工位，自己放、自己拆；电解按槽计，摆几个槽就有几个槽的产量。

use crate::whole_machine_items::{append, parts, register, Entry};
use mw_items::{Catalog, DataError};
use mw_world::{BlockId, Registry};
use serde_json::json;

/// 编号、名字和配料。
const MACHINES: [Entry; 12] = [
    ("plant_terminal_copper", "铜厂房终端", &parts(16, 4, 4)),
    ("copper_flash_shaft_t4", "闪速反应塔", &parts(48, 8, 3)),
    ("copper_flash_settler_t4", "闪速沉淀池", &parts(40, 8, 2)),
    ("copper_converter_t4", "铜吹炼转炉", &parts(32, 16, 3)),
    ("copper_anode_furnace_t4", "阳极炉", &parts(32, 8, 2)),
    ("copper_anode_wheel_t4", "阳极浇铸盘", &parts(24, 16, 2)),
    ("copper_cell_t4", "铜电解槽", &parts(8, 1, 1)),
    ("copper_rod_caster_t4", "铜连铸机", &parts(32, 12, 2)),
    ("copper_wire_mill_t4", "铜拉线机组", &parts(16, 16, 2)),
    ("copper_plate_mill_t4", "铜板压延机", &parts(32, 16, 2)),
    ("copper_foil_drum_t4", "铜箔机", &parts(24, 12, 3)),
    ("copper_busbar_press_t4", "铜排轧机", &parts(24, 12, 2)),
];

/// 厂内流转的中间料和本厂新增的成品：编号、名字、颜色。
const GOODS: [(&str, &str, u32); 7] = [
    ("copper_charge", "铜熔炼料", 0x8a_6f_55),
    ("copper_matte", "铜锍", 0x6e_55_48),
    ("blister_copper", "粗铜", 0x9a_5a_3c),
    ("copper_anode", "铜阳极板", 0xb8_6c_44),
    ("copper_cathode", "阴极铜", 0xe0_8a_5a),
    ("copper_foil", "铜箔", 0xf0_a0_70),
    ("copper_busbar", "铜排", 0xc8_78_48),
];

/// 中间料和成品的键。它们由厂房工序产出，没有合成配方。
pub fn goods_keys() -> impl Iterator<Item = &'static str> {
    GOODS.iter().map(|g| g.0)
}

/// 登记铜厂设备的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_copperworks_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register(reg, &MACHINES)
}

/// 只追加中间料和成品（没有配方）。核对工序用的物品表（[`crate::default_items_with`]）要它。
pub(crate) fn append_goods(catalog: &mut Catalog) -> Result<(), DataError> {
    let goods = GOODS.iter().map(|(key, name, color)| {
        json!({"key": key, "name": name, "category": "material", "max_stack": 64, "color": color})
    });
    catalog.append(
        &json!({ "items": goods.collect::<Vec<_>>() }).to_string(),
        &json!({ "recipes": [] }).to_string(),
    )
}

/// 追加中间料、成品和设备的物品与装配配方；设备的配料须已在表里。
pub fn append_copperworks(catalog: &mut Catalog) -> Result<(), DataError> {
    append_goods(catalog)?;
    append(catalog, &MACHINES)
}
