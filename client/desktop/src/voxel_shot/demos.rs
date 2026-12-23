//! `MW_DEMO` 的几种现场摆设：掉落物、一排机器、岩浆和火把。

use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;

/// `MW_DEMO=1`：在玩家面前落下几件真实物品（方块、平面物品、一摞），看掉落物的绘制。
pub fn demo_drops(game: &mut VoxelGame) {
    let (feet, look) = (
        game.player().body.pos.as_vec3(),
        game.player().look.direction(),
    );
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
    let feet = game.player().body.pos.as_vec3();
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

/// `MW_DEMO=stream`：在玩家面前用石头砌三级水槽，最高处放水源，流一会儿再拍，看水往哪边流。
pub fn demo_stream(game: &mut VoxelGame, gpu: &mut Renderer) {
    use mw_world::{BlockPos, BlockRegistry, AIR};
    let at = game.player().body.pos.floor().as_ivec3();
    let [stone, water] = ["base:stone", "base:water"].map(|n| game.registry().lookup(n));
    let (Some(stone), Some(water)) = (stone, water) else {
        eprintln!("没有石头或水");
        return;
    };
    // 每级长五格、宽三格，从远处往玩家这边一级级低下来；最低一级宽一倍，看水往两边摊开。
    for z in -18..=-3 {
        let level = ((-3i32 - z) / 5).min(2);
        let wide = if level == 0 { 5 } else { 2 };
        for x in -6..=6i32 {
            for y in -1..=5 {
                let bed = level - 1;
                let wall = x.abs() == wide || z == -18 || z == -3;
                let solid = x.abs() <= wide && (y <= bed || wall && y == bed + 1);
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, if solid { stone } else { AIR });
            }
        }
    }
    game.set_block(BlockPos::new(at.x, at.y + 2, at.z - 17), water);
    run(game, gpu);
}

/// `MW_DEMO=bend`：面前一条平渠，先往玩家流，再往右拐，中途分一股出来，尽头落进低一级的池子，
/// 看转弯、分叉和落水口的流向。
pub fn demo_bend(game: &mut VoxelGame, gpu: &mut Renderer) {
    use mw_world::{BlockPos, BlockRegistry, AIR};
    let at = game.player().body.pos.floor().as_ivec3();
    let [stone, water] = ["base:stone", "base:water"].map(|n| game.registry().lookup(n));
    let (Some(stone), Some(water)) = (stone, water) else {
        eprintln!("没有石头或水");
        return;
    };
    let lane = |x: i32, z: i32| {
        let first = (-4..=-3).contains(&x) && (-9..=-7).contains(&z);
        let across = (-4..=1).contains(&x) && (-8..=-7).contains(&z);
        let branch = (-1..=0).contains(&x) && (-7..=-3).contains(&z);
        first || across || branch
    };
    let pool = |x: i32, z: i32| (2..=5).contains(&x) && (-10..=-4).contains(&z);
    for z in -12..=-1 {
        for x in -6..=8i32 {
            for y in -2..=4 {
                let top = if pool(x, z) {
                    -2
                } else if lane(x, z) {
                    -1
                } else {
                    0
                };
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, if y <= top { stone } else { AIR });
            }
        }
    }
    for x in [-4, -3] {
        game.set_block(BlockPos::new(at.x + x, at.y, at.z - 9), water);
    }
    run(game, gpu);
}

/// `MW_DEMO=tank`：面前一个架高的水池，朝玩家和背后两面是玻璃，看水从侧面看进去有多透。
pub fn demo_tank(game: &mut VoxelGame, gpu: &mut Renderer) {
    use mw_world::{BlockPos, BlockRegistry, AIR};
    let at = game.player().body.pos.floor().as_ivec3();
    let names = ["base:stone", "base:water", "base:glass"];
    let [Some(stone), Some(water), Some(glass)] = names.map(|n| game.registry().lookup(n)) else {
        eprintln!("没有石头、水或玻璃");
        return;
    };
    for z in -30..=-7 {
        for x in -9..=9i32 {
            for y in 0..=5 {
                let inside = x.abs() <= 3 && (-13..=-11).contains(&z);
                let rim = x.abs() <= 4 && (-14..=-10).contains(&z);
                let block = match (y, inside, rim) {
                    (0, _, true) => stone,
                    (1..=3, true, _) => water,
                    (1..=3, _, true) if x.abs() == 4 => stone,
                    (1..=3, _, true) => glass,
                    _ => AIR,
                };
                game.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), block);
            }
        }
    }
    run(game, gpu);
}

/// 让水流一会儿，到铺稳为止。
fn run(game: &mut VoxelGame, gpu: &mut Renderer) {
    for _ in 0..900 {
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        crate::voxel_view::upload(gpu, game, &mut out);
    }
}
