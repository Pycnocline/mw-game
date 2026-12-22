//! 自然小村：走近一座生成出来的村子，三位村民住进去；离开再回来、读档都不会重复。

use glam::Vec3;
use mw_hamlet::{sites_in, CELL};
use mw_play::village::VILLAGER_KIND;
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_worldgen::terrain::LayeredTerrain;

const SEED: i64 = 2026;

fn villagers(game: &VoxelGame) -> usize {
    game.actor_instances(1.0)
        .iter()
        .filter(|a| a.kind_name == VILLAGER_KIND)
        .count()
}

fn run(game: &mut VoxelGame, s: &mut Survival<'_>, frames: u32) {
    for _ in 0..frames {
        game.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn villagers_move_into_a_generated_hamlet_once() {
    let dir = std::env::temp_dir().join(format!("mw-hamlet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 4,
        threads: 2,
        ..StreamConfig::default()
    };
    let (items, _) = default_items().unwrap();
    let mut inv = mw_items::PlayerInv::new();
    inv.sync(&items);
    let r = 3 * CELL;
    let site = sites_in(SEED, &LayeredTerrain::default(), [-r, -r], [r, r])[0];
    let above = Vec3::new(
        site.x as f32 + 0.5,
        site.y as f32 + 6.0,
        site.z as f32 + 3.5,
    );
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let mut game = VoxelGame::open(Some(dir.clone()), SEED, cfg.clone()).unwrap();
    game.teleport(above);
    run(&mut game, &mut s, 900);
    assert_eq!(villagers(&game), 3);

    game.save().unwrap();
    drop(game);
    let mut game = VoxelGame::open(Some(dir.clone()), SEED, cfg).unwrap();
    run(&mut game, &mut s, 600);
    assert_eq!(villagers(&game), 3);
    let _ = std::fs::remove_dir_all(&dir);
}
