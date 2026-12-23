//! 水泥车间端到端：照图纸搭好，石灰岩、黏土、煤、沙和碎石进厂，中间料都留在厂里，出来的是混凝土。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 图纸西北下角在世界里的位置。
const ORIGIN: [i32; 3] = [4, 1, 4];

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(ORIGIN[0] + x, ORIGIN[1] + y, ORIGIN[2] + z)
}

fn build(hall: &mut Hall) -> BlockPos {
    let print = mw_factory_host::HALL_PRINTS
        .iter()
        .find(|p| p.id == "cement_shop")
        .unwrap();
    for (cell, name) in print.layout() {
        hall.put(at(cell), name);
    }
    for z in [2, 4] {
        hall.put(at([35, 1, z]), "cable_t4");
        hall.put(at([36, 1, z]), "creative_source");
    }
    let terminal = at(print.terminal);
    hall.put(terminal, print.terminal_block);
    hall.flush();
    terminal
}

fn stock(hall: &mut Hall) {
    // 一个进料口放一种料。
    let goods = [
        (2, "limestone", 12),
        (4, "clay", 4),
        (6, "coal", 4),
        (8, "sand", 8),
        (10, "cobble", 8),
    ];
    for (z, key, n) in goods {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, n);
        let port = at([0, 1, z]);
        assert_eq!(
            hall.state.industry.with_machine(port, load),
            Some(n),
            "{key}"
        );
    }
}

/// 12 石灰岩配 4 黏土破成 16 份料，磨成生料、预热后仍是 16；窑烧 2 批配 4 煤出 12 熟料；
/// 篦冷后磨成 16 水泥。沙和碎石各 8 只够成型台 2 批（每批用 4 水泥），出 64 混凝土。
#[test]
fn limestone_becomes_concrete() {
    let mut hall = Hall::open(None);
    let terminal = build(&mut hall);
    hall.run(5_000);
    stock(&mut hall);
    hall.run(400_000);
    let view = hall.state.plant_view(terminal).unwrap();
    assert_eq!((view.devices, view.busy), (8, 0), "{view:?}");
    let out = at([34, 1, 30]);
    assert_eq!(hall.output(out, "concrete"), 64, "{view:?}");
    assert_eq!(hall.output(out, "clinker"), 0);
}
