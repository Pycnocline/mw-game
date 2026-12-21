//! 域状态与单机存档格式的互认：存档字节不因接线而变。

use crate::chests::Chests;
use crate::furnaces::{Furnace, Furnaces};
use mw_items::ItemStack;
use mw_mod_containers::Containers;
use mw_mod_drops::DropsSystem;
use mw_world::BlockPos;
use std::sync::Arc;

fn items() -> Arc<mw_items::ItemRegistry> {
    Arc::new(crate::default_items().unwrap().0)
}

#[test]
fn chests_v3_bytes_are_read_and_rewritten_identically_by_the_domain() {
    let items = items();
    let game = crate::VoxelGame::new(7, Default::default()).unwrap();
    let mut chests = Chests::new(game.registry(), items.clone());
    let tool = ItemStack::new(items.id("wooden_pick").unwrap(), 1);
    let worn = items.with_entry(tool, "tool.wear", Some(5u32.to_le_bytes().to_vec()));
    for (i, stack) in [
        ItemStack::new(items.id("cobble").unwrap(), 40),
        ItemStack::new(items.id("dirt").unwrap(), 7),
        worn,
    ]
    .into_iter()
    .enumerate()
    {
        let mut chest = crate::chests::Chest::new(27, items.clone());
        assert_eq!(chest.give(stack), stack.count);
        chests.restore(BlockPos::new(i as i32, 64, -3), chest);
    }
    let bytes = crate::chests_save::encode(&chests).unwrap();
    let domain = Containers::decode(&bytes, items.clone()).unwrap();
    assert_eq!(domain.encode().unwrap(), bytes, "域重写出同样的字节");
}

#[test]
fn drops_bytes_stay_v1_and_survive_a_domain_take() {
    use mw_mod_drops::{DropsDomain, DropsRead, DropsStage, Intent};
    use mw_runtime::action::Domain;
    let items = items();
    let mut drops = DropsSystem::default().with_items(items.clone());
    let dirt = items.id("dirt").unwrap();
    drops.scatter([1.5, 70.0, 2.5], dirt.0, 9, 64, 0.0);
    drops.spawn([3.5, 70.0, 2.5], [0.0; 3], dirt.0, 2, 0.0);
    let before = drops.legacy_bytes();
    assert_eq!(before[0], 1, "接入物品表不改单机的 v1 字节");
    let id = drops.near([1.5, 70.0, 2.5], 0.5)[0].id;
    let intent = Intent::Take {
        id,
        max: u32::MAX,
        expect: None,
    };
    let checked = DropsDomain::check(&drops, &intent).unwrap();
    let mut stage = DropsStage::default();
    DropsDomain::apply(&drops, &mut stage, &checked.plan).unwrap();
    mw_mod_drops::commit(&mut drops, stage, 0);
    let after = drops.legacy_bytes();
    let mut reread = DropsSystem::default().with_items(items);
    reread.load_legacy(&after).unwrap();
    assert_eq!(reread.legacy_bytes(), after);
    assert_ne!(after, before);
}

#[test]
fn furnaces_v2_bytes_are_read_and_rewritten_identically_by_the_domain() {
    let items = items();
    let game = crate::VoxelGame::new(7, Default::default()).unwrap();
    let mut furnaces = Furnaces::new(game.registry());
    let mut f = Furnace::new();
    f.set_slot(0, Some(ItemStack::new(items.id("cobble").unwrap(), 5)), 64);
    f.set_slot(2, Some(ItemStack::new(items.id("coal").unwrap(), 9)), 64);
    f.fuel_left_ms = 7_000;
    f.fuel_max_ms = 32_000;
    f.progress_ms = 1_500;
    f.duration_ms = 10_000;
    f.active_recipe = Some("smelt_stone".into());
    furnaces.restore(BlockPos::new(2, 64, 5), f);
    furnaces.restore(BlockPos::new(-1, 70, 0), Furnace::new());
    let bytes = crate::furnaces_save::encode(&furnaces, &items).unwrap();
    let mut domain = Containers::new(items.clone());
    domain.decode_furnaces(&bytes).unwrap();
    assert_eq!(
        domain.encode_furnaces().unwrap(),
        bytes,
        "域重写出同样的字节"
    );
}

#[test]
#[ignore = "单机容器快照对照计时，不在普通测试中断言速度"]
fn container_snapshot_cost() {
    use super::{Aim, SpecTable, TerrainSnap};
    use mw_mod_terrain::{TerrainRead, TerrainState};
    use mw_world::{BlockRegistry, Chunk, ChunkPos, World};
    use std::{hint::black_box, time::Instant};
    let game = crate::VoxelGame::new(7, Default::default()).unwrap();
    let reg = game.registry();
    let specs = Arc::new(SpecTable::build(reg, game.items(), game.bindings()));
    let mut world = World::new();
    let pos = [8, 8, 8];
    let block = reg.lookup("base:chest").unwrap();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(block));
    let state = TerrainState::default();
    let full = || TerrainSnap::capture(&world, reg, specs.clone(), &state, pos, Aim::Block(pos));
    let one = || TerrainSnap::container(&world, specs.clone(), pos);
    let a = full();
    let b = one();
    assert_eq!(b.block(pos), Some(block));
    assert_eq!(a.block(pos), b.block(pos));
    for x in 1..=15 {
        assert_eq!(a.solid([x, 8, 8]), b.solid([x, 8, 8]));
    }
    for (name, f, n) in [
        ("full", &full as &dyn Fn() -> TerrainSnap, 100),
        ("one", &one, 100_000),
    ] {
        let start = Instant::now();
        for _ in 0..n {
            black_box(f());
        }
        eprintln!("{name} {} ns/op", start.elapsed().as_nanos() / n);
    }
}
