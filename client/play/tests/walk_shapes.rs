//! 不满一格的实心方块：挡人的盒子和看到、点到的是同一份，服务端登记的那份也要一致。
//!
//! 清单在 `network/src/authority/block_table/walk_shapes.txt`（权威端不读资源包）。
//! 改了默认资源包或代码里的外形后，用 `MW_WRITE_SHAPES=1 cargo test --test walk_shapes` 重写。
#![cfg(feature = "factory")]
use mw_play::VoxelGame;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::walk::{is_barrier, raise_barrier, walk_boxes};
use mw_world::{
    selection_boxes, Aabb, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Shape, World,
};

const LIST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../network/src/authority/block_table/walk_shapes.txt"
);

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(&templates, &read("blocks.json"), &mw_play::conduit_group).unwrap()
}

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with(&pack_models(), None, 7, cfg).unwrap()
}

fn line(name: &str, boxes: &[Aabb]) -> String {
    let boxes: Vec<String> = boxes
        .iter()
        .map(|b| {
            let n: Vec<String> = b.min.iter().chain(&b.max).map(u8::to_string).collect();
            n.join(" ")
        })
        .collect();
    format!("{name}\t{}\n", boxes.join(";"))
}

#[test]
fn partial_blocks_collide_where_they_are_drawn_and_the_server_agrees() {
    let game = open();
    let reg = game.registry();
    let pos = BlockPos::new(4, 4, 4);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let mut list = Vec::new();
    for id in (0..reg.len()).map(|i| BlockId(i as u32)) {
        let def = reg.def(id).unwrap();
        if !def.solid || matches!(def.shape, Shape::Full) {
            continue;
        }
        world.set_block(pos, id);
        let walk = walk_boxes(&world, reg, pos).expect(&def.name);
        let Some(seen) = selection_boxes(&world, reg, pos) else {
            panic!("{}：不满一格却没有点选盒子", def.name);
        };
        // 开着的门让开，不用登记。
        if walk.is_empty() {
            assert!(def.name.ends_with("_open"), "{}", def.name);
            continue;
        }
        let expected: Vec<Aabb> = match is_barrier(&def.name) {
            true => seen.iter().copied().map(raise_barrier).collect(),
            false => seen.clone(),
        };
        assert_eq!(walk, expected, "{}", def.name);
        list.push(line(&def.name, &seen));
    }
    list.sort();
    let text = list.concat();
    if std::env::var_os("MW_WRITE_SHAPES").is_some() {
        std::fs::write(LIST, &text).unwrap();
    }
    let saved = std::fs::read_to_string(LIST).unwrap().replace('\r', "");
    for (got, want) in text.lines().zip(saved.lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(text.lines().count(), saved.lines().count());
}
