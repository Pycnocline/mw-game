//! 储罐窗口：连柱内容按罐从下往上给出，只读查询不建罐，编码拒绝损坏字节。

use mw_factory_host::{FactoryState, TankCell, TankWindow};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn at(y: i32) -> BlockPos {
    BlockPos::new(1, y, 1)
}

fn site() -> (Registry, World, FactoryState) {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let (items, recipes) = mw_content::default_items().unwrap();
    let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    (reg, world, state)
}

#[test]
fn a_column_is_listed_bottom_up_with_the_looked_at_cell_marked() {
    let (reg, mut world, mut state) = site();
    for y in 1..=3 {
        world.set_block(at(y), reg.lookup("base:tank").unwrap());
    }
    let fluid = 1;
    let key = state.industry.fluid_key(fluid).expect("fluid 1").to_owned();
    let t = state.tanks.tank_at(&world, at(1)).unwrap();
    assert_eq!(t.write().unwrap().fill(fluid, 12_000).unwrap(), 12_000);
    let t = state.tanks.tank_at(&world, at(2)).unwrap();
    assert_eq!(t.write().unwrap().fill(fluid, 5_000).unwrap(), 5_000);

    let win = state.tank_window(&world, at(2), 9).expect("a tank");
    assert_eq!((win.rev, win.at), (9, 1));
    let full = TankCell {
        fluid: Some(key.clone()),
        amount: 12_000,
        capacity: 12_000,
    };
    let half = TankCell {
        amount: 5_000,
        ..full.clone()
    };
    // 第三个罐还没被用到过：按空罐算，容量照常。
    let empty = TankCell {
        fluid: None,
        amount: 0,
        capacity: 12_000,
    };
    assert_eq!(win.cells, vec![full, half, empty]);
    assert_eq!((win.total(), win.capacity()), (17_000, 36_000));
    let top = state.tank_window(&world, at(3), 9).unwrap();
    assert_eq!(top.at, 2);
}

#[test]
fn a_query_does_not_create_tanks_and_a_non_tank_has_no_window() {
    let (reg, mut world, state) = site();
    world.set_block(at(1), reg.lookup("base:tank").unwrap());
    assert!(state.tank_window(&world, at(1), 0).is_some());
    assert_eq!(state.tanks.built(), 0, "只读查询不该建罐");
    assert!(state.tank_window(&world, at(5), 0).is_none());
}

#[test]
fn the_window_round_trips_and_rejects_damaged_bytes() {
    let win = TankWindow {
        rev: 3,
        at: 1,
        cells: vec![
            TankCell {
                fluid: Some("water".into()),
                amount: 100,
                capacity: 12_000,
            },
            TankCell {
                fluid: None,
                amount: 0,
                capacity: 12_000,
            },
        ],
    };
    let bytes = win.encode();
    assert!(TankWindow::is_tank(&bytes));
    assert_eq!(TankWindow::decode(&bytes).unwrap(), win);
    assert!(TankWindow::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut more = bytes.clone();
    more.push(0);
    assert!(TankWindow::decode(&more).is_err());
    let mut other = bytes.clone();
    other[0] = b'P';
    assert!(TankWindow::decode(&other).is_err());
    // 所在格越界、存量超容量都拒绝。
    let mut bad_at = bytes.clone();
    bad_at[9] = 2;
    assert!(TankWindow::decode(&bad_at).is_err());
    let over = TankWindow {
        cells: vec![TankCell {
            fluid: None,
            amount: 5,
            capacity: 4,
        }],
        at: 0,
        ..win
    };
    assert!(TankWindow::decode(&over.encode()).is_err());
}
