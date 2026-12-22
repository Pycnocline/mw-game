//! 储罐窗口：服务端按镜像世界回答连柱内容，查询不改工厂状态与修订。

use super::domain_tests::{plan, registry, POS};
use super::*;
use crate::authority::pack_wire;
use mw_factory_host::TankWindow;
use mw_world::{BlockRegistry, Chunk, AIR};

fn host_with_tanks() -> FactoryHost {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    let tank = reg.lookup("base:tank").unwrap();
    chunk.set(POS.local(), tank);
    let above = mw_world::BlockPos::new(POS.x, POS.y + 1, POS.z);
    chunk.set(above.local(), tank);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    host
}

#[test]
fn a_tank_answers_with_its_column_and_asking_changes_nothing() {
    let mut host = host_with_tanks();
    let at = [POS.x, POS.y, POS.z];
    let bytes = host.window_data(at).expect("tank window");
    assert!(TankWindow::is_tank(&bytes));
    let win = TankWindow::decode(&bytes).unwrap();
    assert_eq!((win.cells.len(), win.at, win.rev), (2, 0, 0));
    assert_eq!(win.capacity(), 24_000);
    assert_eq!(win.total(), 0);
    // 罐里有了液体，窗口跟着变；同一坐标反复查询结果相同、修订不动。
    let id = host.state.industry.fluid_key(1).map(str::to_owned);
    let t = host.state.tanks.tank_at(&host.mirror, POS).unwrap();
    t.write().unwrap().fill(1, 7_000).unwrap();
    let again = TankWindow::decode(&host.window_data(at).unwrap()).unwrap();
    assert_eq!(again.cells[0].amount, 7_000);
    assert_eq!(again.cells[0].fluid, id);
    assert_eq!(host.window_data(at), host.window_data(at));
    assert_eq!(host.rev(), 0);
    assert_eq!(host.window_data([9, 9, 9]), None);
}
