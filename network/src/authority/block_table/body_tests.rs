//! 方块表认整机的检查。

use super::*;
use mw_world::{BlockPos, Registry};

/// 单机用的登记表，和照它的名单建的服务端方块表。
fn tables() -> (Registry, BlockTable) {
    let mut reg = Registry::new();
    mw_packs::register_machine_bodies(&mut reg).unwrap();
    let names: Vec<String> = (0..reg.len() as u32)
        .map(|i| reg.def(BlockId(i)).unwrap().name.clone())
        .collect();
    let items = mw_sandbox::builtin().unwrap().0;
    let table = BlockTable::build(&names, &items).unwrap();
    (reg, table)
}

/// 整机：放下时按视线转向，每一格都认得主格，拆下来是同一台机器。
#[test]
fn whole_machines_turn_on_placing_and_know_their_cells() {
    let (_, t) = tables();
    let press = t.id("base:press_t3").unwrap();
    let Some(Body::Home(cells)) = t.body(press) else {
        panic!("三档压板机应当占好几格");
    };
    assert_eq!(cells.len(), 21);
    for cell in cells.iter() {
        let fill = t.id(&mw_world::body::fill_name(cell.link)).unwrap();
        assert_eq!(t.body(fill), Some(Body::Fill(cell.link)));
        assert!(t.is_solid(fill));
    }
    let turned: std::collections::BTreeSet<u32> = (0..4)
        .filter_map(|look| t.placed(press, 2, look))
        .map(|id| id.0 - press.0)
        .collect();
    assert_eq!(turned, [0, 1, 2, 3].into());
}

/// 整机的真实外形：每一格挡身体、挡视线的盒子都和单机同一份，梯子前的空处两边都走得进。
#[test]
fn whole_machines_have_the_same_shape_as_in_a_local_game() {
    let (reg, t) = tables();
    let first = reg.lookup("base:refinery_polymerizer_t4").unwrap();
    for turn in 0..4 {
        let home = BlockPos::new(16, 0, 16);
        let block = BlockId(first.0 + turn);
        let mut world = mw_world::World::new();
        for x in 0..2 {
            for z in 0..2 {
                world.insert_chunk(
                    mw_world::ChunkPos::new(x, 0, z),
                    mw_world::Chunk::filled(AIR),
                );
            }
        }
        world.set_block_with(home, block, &reg);
        let events = world.drain_events();
        assert!(mw_world::body::mend(&mut world, &reg, &events).is_empty());
        let mut partly = 0;
        for at in mw_world::body::cells_of(&reg, home, block) {
            let local = mw_world::walk::walk_boxes(&world, &reg, at).unwrap();
            let served = t.walk_boxes(&world, at);
            assert_eq!(served.as_slice(), &local[..], "朝向 {turn} 的 {at:?}");
            let sight = mw_world::hull_sight(&world, &reg, at).unwrap();
            assert_eq!(t.sight_at(&world, at), sight, "朝向 {turn} 的 {at:?}");
            partly += usize::from(local != [mw_world::state::Aabb::FULL]);
        }
        assert!(partly > 50, "大多数格子不是满的，实际 {partly} 格");
    }
}
