//! `MW_DEMO` 的几种现场摆设：掉落物、一排机器、岩浆和火把。

use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;

/// `MW_DEMO=1`：在玩家面前落下几件真实物品（方块、平面物品、一摞），看掉落物的绘制。
pub fn demo_drops(game: &mut VoxelGame) {
    let (feet, look) = (game.player().body.pos, game.player().look.direction());
    let fwd = Vec3::new(look.x, 0., look.z).normalize_or_zero();
    let right = Vec3::new(-fwd.z, 0., fwd.x);
    let list = [
        ("stone", 1),
        ("grass", 1),
        ("planks", 1),
        ("charcoal", 1),
        ("iron_plate", 1),
        ("sand", 40),
    ];
    for (i, (key, count)) in list.iter().enumerate() {
        let at = feet + fwd * 2.5 + right * (i as f32 - 2.5) * 0.7 + Vec3::Y * 0.5;
        game.drop_by_key(at.to_array(), key, *count);
    }
    for _ in 0..90 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    // 掉落物后面站一只被动生物，验证生物也被画出来。
    let spot = feet + fwd * 5.0;
    game.spawn_wanderer_at([spot.x, feet.y, spot.z]);
    // 低头看地面，掉落物才在画面里。
    game.player_mut().look.pitch = -0.55;
}

/// `MW_DEMO=1`：在玩家面前的地上摆一排机器和线缆，看三维模型。
pub fn demo_row(game: &mut VoxelGame) {
    use mw_world::{BlockPos, BlockRegistry};
    let feet = game.player().body.pos;
    let (x, y, z) = (
        feet.x.floor() as i32,
        feet.y.floor() as i32,
        feet.z.floor() as i32 - 4,
    );
    let row = [
        "base:generator",
        "base:cable_t1",
        "base:cable_t3",
        "base:cable_t5",
        "base:press",
        "base:pipe_t2",
        "base:assembler",
        "base:steam_engine_t0",
        "base:steam_engine_t1",
        "base:boiler_small_t0",
        "base:steam_tank_t0",
    ];
    for (i, name) in row.iter().enumerate() {
        if let Some(id) = game.registry().lookup(name) {
            game.set_block(BlockPos::new(x - 6 + i as i32, y, z), id);
        }
    }
}

/// `MW_DEMO=lights`：在玩家面前围出一小块岩浆，两边放火把，看灯火的颜色和范围。
pub fn demo_lights(game: &mut VoxelGame) {
    use mw_world::{BlockPos, BlockRegistry};
    let at = game.player().body.pos.floor().as_ivec3();
    for (name, spots) in [
        ("base:lava", &[(-1, -1, -6), (0, -1, -6), (0, -1, -7)][..]),
        ("base:torch_floor", &[(-5, 0, -5), (5, 0, -8)][..]),
    ] {
        let Some(id) = game.registry().lookup(name) else {
            eprintln!("没有方块 {name}");
            continue;
        };
        for (x, y, z) in spots {
            game.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), id);
        }
    }
}
