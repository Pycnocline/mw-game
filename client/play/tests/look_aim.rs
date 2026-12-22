//! 准星对着不同东西时出哪张卡：生物、水与熔岩、方块，以及什么都没对着。
use glam::Vec3;
use mw_play::{VoxelGame, WANDERER_KIND};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 场地在高空，周围没有别的东西。
const Y: i32 = 180;

/// 人悬在场地上朝正东看，眼前清空。
fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    g.player_mut().body.can_fly = true;
    g.player_mut().body.flying = true;
    g.player_mut().teleport(Vec3::new(0.5, Y as f32, 0.5));
    g.player_mut().look.yaw = std::f32::consts::FRAC_PI_2;
    g.player_mut().look.pitch = 0.0;
    for _ in 0..500 {
        g.frame(&FrameInput::default(), 0.016);
        if g.block(BlockPos::new(8, Y, 0)).is_some() {
            return g;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入");
}

fn put(g: &mut VoxelGame, x: i32, y: i32, name: &str) {
    let id = g.registry().lookup(name).unwrap_or(AIR);
    g.set_block(BlockPos::new(x, y, 0), id);
}

/// 走一帧后问准星对着什么，返回卡上的各行。
fn card(g: &mut VoxelGame) -> Option<Vec<String>> {
    let out = g.frame(&FrameInput::default(), 0.016);
    g.look_aimed(out.target, false, None).map(|c| c.lines)
}

/// 眼睛所在那一层。
fn eye_y(g: &VoxelGame) -> i32 {
    g.player().camera().eye.y.floor() as i32
}

#[test]
fn nothing_in_front_means_no_card_and_a_block_has_one() {
    let mut g = open();
    assert_eq!(card(&mut g), None);
    let y = eye_y(&g);
    put(&mut g, 3, y, "base:planks");
    assert_eq!(card(&mut g).unwrap()[0], "木板");
}

#[test]
fn water_and_lava_have_cards_but_not_while_inside_them() {
    let mut g = open();
    let y = eye_y(&g);
    put(&mut g, 4, y, "base:planks");
    for (name, title) in [("base:water", "水"), ("base:lava", "熔岩")] {
        put(&mut g, 2, y, name);
        let lines = card(&mut g).unwrap();
        assert_eq!(lines[0], title);
        assert_eq!(lines[1], format!("{name} · 来源 base"));
    }
    // 眼睛泡在水里：照样看得到对面的方块。
    put(&mut g, 2, y, "base:water");
    put(&mut g, 0, y, "base:water");
    assert_eq!(card(&mut g).unwrap()[0], "木板");
}

#[test]
fn a_creature_in_front_of_a_block_wins() {
    let mut g = open();
    let y = eye_y(&g);
    put(&mut g, 4, y, "base:planks");
    let feet = [2_500, i64::from(y) * 1000 - 500, 500];
    g.spawn_passive_actor(feet.map(|v| v as i32), mw_runtime::Residency::Persistent);
    let lines = card(&mut g).unwrap();
    assert_eq!(lines[0], "游荡生物");
    assert_eq!(lines[1], format!("{WANDERER_KIND} · 来源 base"));
}
