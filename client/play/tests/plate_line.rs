//! 足尺寸压板线在真实一局里：拿着一件对准已放好的一件就接上，连成线后从任意一格接电、进料，整批压，画面跟着走。
#![cfg(feature = "factory")]

use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_machine::Diagnosis;
use mw_play::{conduit_group, default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates, rig::Look};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::Duration;

const PIECES: [&str; 4] = ["press_t5", "mill_stand", "mill_cooling", "mill_coiler"];

fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = read("blocks.json");
    let mut models = Models::from_pack(&templates, &blocks, &conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 1. / 60.);
    }
}

fn put(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = g.registry().lookup(&format!("base:{name}")).unwrap();
    assert!(g.set_block(at, id).is_some(), "{name} 没放上");
}

/// 半空里一块大平台，玩家站在上面朝南看；返回玩家前方第三格，加热炉的主格放在那里。
fn game() -> (VoxelGame, BlockPos) {
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open_with(&models(), None, 7, cfg).unwrap();
    let p = g.player().body.pos.floor().as_ivec3();
    let floor = BlockPos::new(p.x, p.y + 12, p.z);
    for _ in 0..3000 {
        run(&mut g, 1);
        let far = [[-70, 0, 0], [15, 14, 30], [-70, 14, 30], [15, 0, 0]];
        if g.stream_is_idle() && far.iter().all(|d| g.block(floor.offset(*d)).is_some()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let stone = g.registry().lookup("base:stone").unwrap();
    for x in -70..=15 {
        for z in -3..=30 {
            g.set_block(floor.offset([x, 0, z]), stone);
            for y in 1..=13 {
                let at = floor.offset([x, y, z]);
                if g.block(at) != Some(AIR) {
                    g.set_block(at, AIR);
                }
            }
        }
    }
    let player = g.player_mut();
    player.body.pos = glam::DVec3::new(
        floor.x as f64 + 0.5,
        floor.y as f64 + 1.,
        floor.z as f64 + 0.5,
    );
    player.body.vel = Vec3::ZERO;
    player.look.yaw = 180f32.to_radians();
    player.look.pitch = -0.2;
    run(&mut g, 5);
    (g, floor.offset([0, 1, 3]))
}

/// 放好加热炉，再拿着其余各件一次次对着它点右键。
fn build(g: &mut VoxelGame, furnace: BlockPos) {
    put(g, furnace, "mill_furnace");
    run(g, 3);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    for (slot, name) in PIECES.iter().enumerate() {
        inv.inv
            .set(slot, Some(ItemStack::new(items.id(name).unwrap(), 1)));
    }
    for (slot, piece) in PIECES.iter().enumerate() {
        for use_pressed in [false, true, false] {
            let input = FrameInput {
                use_pressed,
                use_held: use_pressed,
                slot_key: Some(slot),
                ..FrameInput::default()
            };
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode: Mode::Survival,
            };
            g.frame_with(&input, 0.25, &mut s);
        }
        assert!(inv.inv.get(slot).is_none(), "{piece} 没用掉");
    }
}

#[test]
fn pieces_join_by_aiming_and_the_line_runs_from_any_cell() {
    let (mut g, furnace) = game();
    build(&mut g, furnace);
    run(&mut g, 4);
    // 朝南看着放，正面朝北，线往西边（玩家右手）还是东边由朝向定：朝北时往东排。
    let press = furnace.offset([13, 0, 0]);
    let coiler = furnace.offset([13 + 6 + 9 + 15, 0, 0]);
    for (at, name) in [(press, "press_t5"), (coiler, "mill_coiler")] {
        let id = g.registry().lookup(&format!("base:{name}")).unwrap();
        assert_eq!(g.block(at), Some(id), "{name}");
    }
    assert_eq!(g.rig_stands().len(), 5, "停着时没有钢在走");

    // 控制柜和配电柜背靠加热炉，配齐才开工；每件点开是自己的页面。
    let held = |g: &mut VoxelGame| g.industry().unwrap().shop.diagnose(press);
    assert_eq!(held(&mut g), Some(Diagnosis::Unserved));
    put(&mut g, furnace.offset([-1, 0, 14]), "plant_control:south");
    put(&mut g, furnace.offset([2, 0, 14]), "plant_power:south");
    run(&mut g, 4);
    assert_ne!(held(&mut g), Some(Diagnosis::Unserved));
    assert!(g.site_page_at(coiler).is_some() && g.site_page_at(press).is_none());

    // 电从卷取机最东头的走道接，料从加热炉最西头进。
    put(&mut g, coiler.offset([9, 1, 1]), "cable_t5");
    put(&mut g, coiler.offset([10, 1, 1]), "creative_source");
    let source = furnace.offset([-13, 0, 6]);
    put(&mut g, source, "crusher");
    put(&mut g, source.offset([1, 0, 0]), "pipe_t0");
    put(&mut g, source.offset([2, 0, 0]), "pipe_t0");
    run(&mut g, 4);
    let ind = g.industry().unwrap();
    assert!(ind.use_block(coiler.offset([10, 1, 1])), "电源调到五档");
    let ingot = ind.items().id("iron_ingot").unwrap().0;
    let plate = ind.items().id("iron_plate").unwrap().0;
    ind.with_machine(source, |m| m.output.insert(ingot, 24));
    let recipes = ind.shop.recipes_at(press);
    let rolls = recipes.iter().find(|r| r.outputs[0].0 == plate).unwrap().id;
    ind.shop.set_recipe_choice(press, Some(rolls)).unwrap();
    let (mut ran, mut made) = (false, 0);
    for _ in 0..200 {
        run(&mut g, 10);
        let mut stands = g.rig_stands();
        // 送料的粉碎机和背后两台柜子也有造型，不算在线里。
        let feeder = source.x as f32;
        let cabinet = furnace.z as f32 + 14.;
        stands.retain(|s| s.placed.at[0] != feeder && s.placed.at[2] != cabinet);
        if stands.len() == 6 {
            ran = true;
            let line = &stands[..5];
            assert!(line.iter().all(|s| s.placed.look == Look::Run));
            let first = line[0].placed.seconds;
            assert!(line.iter().all(|s| s.placed.seconds == first), "同一个节拍");
            let steel = &stands[5].placed;
            assert_eq!(
                steel.at,
                [furnace.x as f32 - 10., furnace.y as f32, furnace.z as f32]
            );
        }
        let ind = g.industry().unwrap();
        made = ind.with_machine(press, |m| m.output.count(plate)).unwrap();
        if made > 0 && ran {
            break;
        }
    }
    assert!(
        ran && made > 0,
        "开过工 {ran}，压出 {made} 块，{:?}",
        g.industry().unwrap().shop.diagnose(press)
    );
}
