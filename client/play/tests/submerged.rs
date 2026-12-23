//! 镜头在不在水里：水草站在水里的格子也算水，头顶的水面不能因此算低。
use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

#[test]
fn plants_standing_in_water_are_under_water_too() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let id = |name| g.registry().lookup(name).expect("已登记");
    let [stone, water, lava, plant] =
        ["base:stone", "base:water", "base:lava", "base:sea_grass"].map(id);
    // 悬空的石头池子，里面三格见方、三格深。
    let feet = g.player().body.pos.floor().as_ivec3();
    let at = |x: i32, y: i32, z: i32| BlockPos::new(feet.x + x, feet.y + 6 + y, feet.z + z);
    for (x, y, z) in
        (-2i32..=2).flat_map(|x| (-1..=2).flat_map(move |y| (-2i32..=2).map(move |z| (x, y, z))))
    {
        let wall = x.abs() == 2 || z.abs() == 2 || y == -1;
        g.set_block(at(x, y, z), if wall { stone } else { water });
    }
    let eye = |y: f32| {
        Vec3::new(
            feet.x as f32 + 0.5,
            (feet.y + 6) as f32 + y,
            feet.z as f32 + 0.5,
        )
    };
    let open = g.submerged_at(eye(0.5)).expect("在水里");
    assert!(
        open.surface > eye(2.5).y && open.surface < eye(3.).y,
        "{open:?}"
    );
    assert!(g.submerged_at(eye(2.99)).is_none(), "露出水面");
    let cell = |y: i32| [feet.x, feet.y + 6 + y, feet.z];
    assert_eq!(g.liquid_top(cell(2)), Some(open.surface));
    assert_eq!(g.liquid_top(cell(3)), None);
    // 从池底一直长到水面的水草。
    for y in 0..3 {
        g.set_block(at(0, y, 0), plant);
    }
    for y in [0.5, 1.5, 2.5] {
        let there = g.submerged_at(eye(y)).expect("在水草里也是在水里");
        assert_eq!(there.surface, open.surface);
    }
    assert_eq!(g.liquid_top(cell(2)), Some(open.surface));
    // 岩浆不透光，不归水下画面管。
    for y in 0..3 {
        g.set_block(at(0, y, 0), AIR);
        g.set_block(at(0, y, 0), lava);
    }
    assert!(g.submerged_at(eye(0.5)).is_none());
    assert!(g.head_in_lava(eye(0.5)), "头在熔岩里");
    assert!(!g.head_in_lava(eye(3.5)), "露出熔岩");
}
