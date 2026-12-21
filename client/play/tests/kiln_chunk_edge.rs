#![cfg(feature = "factory")]
//! 跨区块边界的多方块读档后仍成形（#1595）：窑体的控制器放在区块的 z 起始面上，十五块砖的外壁伸进
//! z-1 的相邻区块，读档后等那一块流入，窑仍成形。窑体只有一个控制器，所以被跟踪与成形的结构都是 1 个。
//!
#[allow(dead_code)]
mod common;
use common::{cfg, pump_pos, run};
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};
use std::time::Duration;

fn place(g: &mut VoxelGame, p: BlockPos, key: &str) {
    let id = g.registry().lookup(&format!("base:{key}")).unwrap();
    g.set_block(p, id).unwrap();
}

#[test]
fn a_kiln_across_a_chunk_edge_still_forms_after_reload() {
    let path = std::env::temp_dir().join(format!("mw-kiln-edge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let p = pump_pos(&g);
    // 控制器在区块 z 起始面（z 是 16 的倍数），y 离地三格并避开区块的 y 边界，x 取区块内（窑体沿 x 伸 3 格、向 -x 一格口），外壁因此只跨 z 边界。
    let mut y = p.y + 12;
    if matches!(y.rem_euclid(16), 0 | 1 | 14 | 15) {
        y += 4;
    }
    let z = p.z.div_euclid(16) * 16;
    let origin = BlockPos::new(p.x.div_euclid(16) * 16 + 4, y, z);
    place(&mut g, origin, "kiln_ctrl");
    place(&mut g, origin.offset([-1, 0, 0]), "kiln_port");
    for d in mw_mod_structure::kiln_bricks() {
        place(&mut g, origin.offset(d), "kiln_brick");
    }
    g.frame(&Default::default(), 0.);
    let before = g.production_snapshot().structures;
    assert_eq!((before.formed, before.tracked), (1, 1), "摆好后成形");
    g.save().unwrap();
    drop(g);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    for _ in 0..2000 {
        g.frame(&Default::default(), 0.);
        let loaded = [[0, 0, 0], [0, 0, -1], [3, 0, -1], [-1, 0, 0]]
            .iter()
            .all(|d| g.block(origin.offset(*d)).is_some());
        if loaded {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    for _ in 0..50 {
        g.frame(&Default::default(), 0.);
    }
    let after = g.production_snapshot().structures;
    assert_eq!((after.formed, after.tracked), (1, 1), "读档后仍成形");
    let _ = std::fs::remove_dir_all(&path);
}
