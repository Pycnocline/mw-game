//! 两格长的床在单机里：人站在被面上，不是整格高；两半都能睡。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, PackConfig, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::walk::walk_boxes;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World};

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(&templates, &read("blocks.json"), &mw_play::conduit_group).unwrap()
}

#[test]
fn both_halves_are_low_and_the_mattress_tops_match() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = VoxelGame::open_with_packs(
        &pack_models(),
        None,
        7,
        cfg,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let reg = game.registry();
    let pos = BlockPos::new(4, 4, 4);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    for name in mw_sandbox::bed::names() {
        world.set_block(pos, reg.lookup(&name).unwrap());
        let boxes = walk_boxes(&world, reg, pos).unwrap();
        // 床中间那一点只会踩到 9/16 高的被面。
        let top = boxes
            .iter()
            .filter(|b| b.min[0] <= 16 && b.max[0] >= 16 && b.min[2] <= 16 && b.max[2] >= 16)
            .map(|b| b.max[1])
            .max();
        assert_eq!(top, Some(mw_sandbox::bed::BED_HEIGHT), "{name}");
        assert!(boxes.iter().all(|b| b.max[1] < 32), "{name}");
    }
}

/// 右键放一张、挖掉床头：两格一起出现，一起消失，只回来一张。
#[test]
fn placing_takes_two_cells_and_breaking_the_head_returns_one_bed() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let bed = items.id("bed").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    // 等区块载好、人落稳，再取脚下那一格。
    for _ in 0..600 {
        std::thread::sleep(std::time::Duration::from_millis(1));
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    let feet = g.player().body.pos.floor().as_ivec3();
    let floor = BlockPos::new(feet.x, feet.y - 1, feet.z);
    // 垫一块 5×5 的石台，站台比地面高，床放在前面两格。
    let stone = g.registry().lookup("base:stone").unwrap();
    for dx in -3..=3 {
        for dz in -5..=2 {
            g.set_block(floor.offset([dx, 0, dz]), stone).unwrap();
            for dy in 1..4 {
                if dx != 0 || dz != 0 {
                    g.set_block(floor.offset([dx, dy, dz]), mw_world::AIR)
                        .unwrap();
                }
            }
        }
    }
    let foot = floor.offset([0, 1, -2]);
    let count = |s: &Survival<'_>| s.inv.inv.count(bed);
    s.inv.inv.set(s.inv.selected, Some(ItemStack::new(bed, 1)));
    let block = |g: &VoxelGame, n: &str| g.registry().lookup(n).unwrap();
    // 从平视慢慢低头，直到准星落在床尾脚下那块石头上。
    for _ in 0..400 {
        let tilt = FrameInput {
            mouse_delta: glam::Vec2::new(0., 4.),
            ..FrameInput::default()
        };
        let hit = g.frame_with(&tilt, 0.016, &mut s).target;
        if hit.is_some_and(|h| h.cell.y == floor.y && h.cell.z == foot.z) {
            break;
        }
    }
    let click = FrameInput {
        use_pressed: true,
        holds_block: true,
        ..FrameInput::default()
    };
    g.frame_with(&click, 0.016, &mut s);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let head = foot.offset([0, 0, -1]);
    assert_eq!(g.block(foot), Some(block(&g, "base:bed:south")));
    assert_eq!(g.block(head), Some(block(&g, "base:bed_head:south")));
    assert_eq!(count(&s), 0);
    let dig = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    for _ in 0..400 {
        g.frame_with(&dig, 0.016, &mut s);
        if g.block(foot) == Some(mw_world::AIR) || g.block(head) == Some(mw_world::AIR) {
            break;
        }
    }
    for _ in 0..200 {
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
    }
    assert_eq!(g.block(foot), Some(mw_world::AIR));
    assert_eq!(g.block(head), Some(mw_world::AIR));
    assert!(count(&s) <= 1, "只掉一张床");
}
