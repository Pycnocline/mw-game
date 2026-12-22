//! 大型发电设备的配套厂房（单机与服务端共用的模块图）：照图搭出来，设备照样成形，大堆芯能开满。
//!
//! 手算反应堆大楼的净空：
//! - 方座内 29×29×14 = 11,774 格；
//! - 圆筒内每层是离中心距离平方不超过 110 的格子，349 格，7 层共 2,443 格；
//! - 池子里每层是距离平方不超过 74 的 241 格，13 层共 3,133 格；
//! - 合计 17,350 格，扣掉看台、灯和格架只会更少，一台排风扇管 5,000 格，要 4 台，图里正好 4 台。

mod grand_kit;

use grand_kit::{at, Site, GRAND, POOL, STEAM};
use mw_world::{BlockAccess, BlockPos, Chunk, ChunkPos, AIR};

const TERMINAL: [i32; 3] = [5, 1, -5];
const INLETS: [[i32; 3]; 4] = grand_kit::INLETS;

/// 厂房比测试场地大，补上四周的空区块。
fn roomy() -> Site {
    let mut s = Site::open();
    for cx in -6..=2 {
        for cz in -2..=2 {
            for cy in 0..=2 {
                let pos = ChunkPos::new(cx, cy, cz);
                if s.world.chunk(pos).is_none() {
                    s.world.insert_chunk(pos, Chunk::filled(AIR));
                }
            }
        }
    }
    s
}

fn raise(s: &mut Site, controller: BlockPos) -> usize {
    let cells = s.state.structures.hall_cells(controller, &s.reg).unwrap();
    for &(pos, block) in &cells {
        s.world.set_block(pos, block);
    }
    s.flush();
    cells.iter().filter(|c| c.1 != AIR).count()
}

#[test]
fn the_reactor_building_is_sealed_and_has_enough_fans() {
    let mut s = roomy();
    s.pool(&STEAM);
    s.wake(1);
    assert!(s.state.structures.formed(POOL));
    assert!(raise(&mut s, POOL) > 3_000);
    assert!(s.state.structures.formed(POOL), "厂房占了设备的格子");
    s.state.advance(5_000).unwrap();
    s.flush();
    let view = s.state.plant_view(at(TERMINAL)).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!(s.state.powerplants.shelter(POOL), Some(true));
}

#[test]
fn the_turbine_hall_leaves_the_set_and_its_ports_alone() {
    let mut s = roomy();
    s.grand(&INLETS, &grand_kit::OUTLETS);
    assert!(s.state.structures.formed(GRAND));
    assert!(raise(&mut s, GRAND) > 5_000);
    assert!(s.state.structures.formed(GRAND), "厂房占了设备的格子");
    // 机组朝西，轴向 +z 变成 +x；进汽口前、冷凝水口下都要留空，好接管。
    for d in INLETS {
        assert_eq!(s.world.block(at([d[0] + 1, d[1], d[2]])), Some(AIR));
    }
    for x in grand_kit::OUTLETS {
        assert_eq!(s.world.block(at([x, -5, 8])), Some(AIR));
    }
}

#[test]
fn small_plants_have_no_hall() {
    let mut s = roomy();
    s.put(at([0, 0, 0]), "turbine_controller_t3");
    s.flush();
    assert!(s
        .state
        .structures
        .hall_cells(at([0, 0, 0]), &s.reg)
        .is_none());
    let id = |name| mw_world::BlockRegistry::lookup(&s.reg, name).unwrap();
    assert!(!s
        .state
        .structures
        .has_hall(id("base:turbine_controller_t3")));
    assert!(s
        .state
        .structures
        .has_hall(id("base:pool_core_controller_t6")));
}
