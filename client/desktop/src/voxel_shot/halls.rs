//! `MW_DEMO=halls`：在玩家旁边平整一块地，放下 `MW_HALL` 指定的控制器，连配套厂房一起搭好再拍。
//!
//! `MW_HALL=方块名,东,上,南`（不带前缀，偏移从玩家脚下算），多座用分号隔开。

use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 一帧帧推进，等结构查清、方块铺完。
fn frames(game: &mut VoxelGame, n: u32) {
    for _ in 0..n {
        game.frame(&Default::default(), 0.016);
        game.megabuild_tick();
    }
}

pub(super) fn build(game: &mut VoxelGame) {
    let list = std::env::var("MW_HALL").unwrap_or_default();
    let feet = game.player().body.pos.floor().as_ivec3();
    let feet = BlockPos::new(feet.x, feet.y, feet.z);
    let soil = game.registry().lookup("base:grass").unwrap_or(AIR);
    for x in -70..=70 {
        for z in -70..=70 {
            for y in -1..=30 {
                let pos = feet.offset([x, y, z]);
                game.set_block(pos, if y < 0 { soil } else { AIR });
            }
        }
    }
    for item in list.split(';') {
        let mut parts = item.split(',');
        let name = format!("base:{}", parts.next().unwrap_or_default().trim());
        let at: Vec<i32> = parts.filter_map(|v| v.trim().parse().ok()).collect();
        let (Some(id), &[x, y, z]) = (game.registry().lookup(&name), &at[..]) else {
            eprintln!("MW_HALL 看不懂：{item}");
            continue;
        };
        let at = feet.offset([x, y, z]);
        game.set_block(at, id);
        frames(game, 5);
        eprintln!("{name}：共 {} 格", game.megabuild_hall(at, None));
        while game.megabuild_remaining() > 0 {
            let before = game.megabuild_remaining();
            frames(game, 20);
            if game.megabuild_remaining() == before {
                eprintln!("还有 {before} 格放不下");
                break;
            }
        }
    }
}
