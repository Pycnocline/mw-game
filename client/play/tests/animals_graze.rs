//! 牲畜会跟着手里的饲料走，同伴被打时会跑开，不穿墙。

#![cfg(feature = "husbandry")]

use mw_play::{
    husbandry_pack, Mode, PackConfig, Survival, VoxelGame, ANIMAL_DAIRY_KIND, FODDER_ITEM,
};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::time::Duration;

#[test]
fn animals_follow_fodder_and_stay_inside_walls() {
    let stream = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::with_packs(vec![husbandry_pack()]);
    let mut game = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        202,
        stream,
        Default::default(),
        packs,
    )
    .unwrap();
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(Duration::from_millis(2));
    }
    let feet = game.player().body.pos;
    let at = |dx: i32, dy: i32, dz: i32| {
        BlockPos::new(
            feet.x.floor() as i32 + dx,
            feet.y.round() as i32 + dy,
            feet.z.floor() as i32 + dz,
        )
    };
    // 一块四面有墙的平地。
    let stone = game.registry().lookup("base:stone").unwrap();
    for (dx, dz) in (-9..=9).flat_map(|x| (-9..=9).map(move |z| (x, z))) {
        let wall = i32::abs(dx) == 9 || i32::abs(dz) == 9;
        game.set_block(at(dx, -1, dz), stone);
        for dy in 0..3 {
            game.set_block(at(dx, dy, dz), if wall { stone } else { mw_world::AIR });
        }
    }
    for _ in 0..20 {
        game.frame(&FrameInput::default(), 0.05);
    }
    let spot = at(6, 0, 0);
    let mm = [spot.x * 1_000 + 500, spot.y * 1_000, spot.z * 1_000 + 500];
    let id = game.spawn_actor_kind(ANIMAL_DAIRY_KIND, mm, None).unwrap();

    let items = game.shared_catalog().0;
    let mut inv = mw_items::PlayerInv::default();
    let fodder = items.id(FODDER_ITEM).unwrap();
    inv.inv.set(0, Some(mw_items::ItemStack::new(fodder, 1)));
    let gap = |g: &VoxelGame| {
        let p = g.actor_record(id).unwrap().pose.pos_mm;
        let me = g.player().body.pos;
        (p[0] as f32 / 1_000.0 - me.x as f32).hypot(p[2] as f32 / 1_000.0 - me.z as f32)
    };
    let before = gap(&game);
    for _ in 0..200 {
        let mut survival = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        game.frame_with(&FrameInput::default(), 0.05, &mut survival);
    }
    let after = gap(&game);
    assert!(
        before > 4.0 && after < 2.6,
        "应该走过来：{before} → {after}"
    );

    // 放下饲料后自己闲逛，走多久都出不了墙。
    for _ in 0..1_200 {
        game.frame(&FrameInput::default(), 0.05);
        let p = game.actor_record(id).unwrap().pose.pos_mm;
        let (dx, dz) = (p[0] / 1_000 - at(0, 0, 0).x, p[2] / 1_000 - at(0, 0, 0).z);
        assert!(
            dx.abs() <= 9 && dz.abs() <= 9 && p[1] == mm[1],
            "出了墙：{p:?}"
        );
    }
}
