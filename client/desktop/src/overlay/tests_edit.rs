//! `//` 与 `/edit` 体素雕刻命令的叠加界面集成测试。

use super::tests::{rig, say};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::{Duration, Instant};

fn load_around_player(g: &mut VoxelGame) -> BlockPos {
    let deadline = Instant::now() + Duration::from_secs(60);
    let p = g.player().body.pos;
    let feet = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let probes = [
        feet.offset([-8, -4, -8]),
        feet.offset([-8, -4, 8]),
        feet.offset([-8, 12, -8]),
        feet.offset([-8, 12, 8]),
        feet.offset([8, -4, -8]),
        feet.offset([8, -4, 8]),
        feet.offset([8, 12, -8]),
        feet.offset([8, 12, 8]),
    ];
    while Instant::now() < deadline && probes.iter().any(|&pos| g.block(pos).is_none()) {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(probes.iter().all(|&pos| g.block(pos).is_some()));
    feet.offset([0, 6, 0])
}

fn id(g: &VoxelGame, name: &str) -> mw_world::BlockId {
    g.registry().lookup(name).unwrap()
}

#[test]
fn edit_requires_cheats_and_supports_alias() {
    let (mut o, mut g, mut u) = rig();
    assert!(say(&mut o, &mut g, &mut u, "//pos1").contains("/cheats on"));
    assert!(say(&mut o, &mut g, &mut u, "/edit size").contains("/cheats on"));
    say(&mut o, &mut g, &mut u, "/cheats on");
    let reply = say(&mut o, &mut g, &mut u, "/edit pos1 ~ ~6 ~");
    assert!(reply.contains("起点"), "{reply}");
    let reply = say(&mut o, &mut g, &mut u, "//pos2 ~2 ~8 ~2");
    assert!(reply.contains("终点"), "{reply}");
    let reply = say(&mut o, &mut g, &mut u, "//size");
    assert!(
        reply.contains("3 × 3 × 3") && reply.contains("27"),
        "{reply}"
    );
    let reply = say(&mut o, &mut g, &mut u, "//expand 1 me");
    assert!(reply.contains("已扩展选区"), "{reply}");
    let reply = say(&mut o, &mut g, &mut u, "//contract 1 ME");
    assert!(reply.contains("已收缩选区"), "{reply}");
    assert!(g.build_outline().is_some());
    let reply = say(&mut o, &mut g, &mut u, "//sel");
    assert!(reply.contains("清空"), "{reply}");
    assert_eq!(g.build_outline(), None);
}

#[test]
fn region_ops_clipboard_rotate_paste_undo_redo() {
    let (mut o, mut g, mut u) = rig();
    say(&mut o, &mut g, &mut u, "/cheats on");
    let base = load_around_player(&mut g);
    let stone = id(&g, "base:stone");
    let dirt = id(&g, "base:dirt");

    say(&mut o, &mut g, &mut u, "//pos1 ~ ~6 ~");
    say(&mut o, &mut g, &mut u, "//pos2 ~2 ~8 ~2");
    assert!(g.build_outline().is_some());
    assert!(say(&mut o, &mut g, &mut u, "//set stone").contains("27"));
    assert_eq!(g.block(base), Some(stone));
    assert_eq!(g.block(base.offset([1, 1, 1])), Some(stone));

    say(&mut o, &mut g, &mut u, "//walls dirt");
    assert_eq!(g.block(base), Some(dirt));
    assert_eq!(g.block(base.offset([1, 1, 1])), Some(stone));

    say(&mut o, &mut g, &mut u, "//replace stone air");
    assert_eq!(g.block(base.offset([1, 1, 1])), Some(AIR));

    // 复制 3x3x3（锚点在玩家脚下），旋转 90° 后粘贴（忽略空气）。
    assert!(say(&mut o, &mut g, &mut u, "//copy").contains("复制"));
    assert!(say(&mut o, &mut g, &mut u, "//rotate 90").contains("90"));
    assert!(say(&mut o, &mut g, &mut u, "//paste -a").contains("已完成"));

    // 撤销与重做应能还原/重新应用。
    let undo_msg = say(&mut o, &mut g, &mut u, "//undo");
    assert!(undo_msg.contains("撤销"), "{undo_msg}");
    let redo_msg = say(&mut o, &mut g, &mut u, "//redo");
    assert!(redo_msg.contains("重做"), "{redo_msg}");

    // 连续撤销回到初始 //set stone。
    say(&mut o, &mut g, &mut u, "//undo 3");
    assert_eq!(g.block(base.offset([1, 1, 1])), Some(stone));
}

#[test]
fn shapes_terrain_wand_brush_and_stateful_guard() {
    let (mut o, mut g, mut u) = rig();
    say(&mut o, &mut g, &mut u, "/cheats on");
    let base = load_around_player(&mut g);
    let stone = id(&g, "base:stone");

    let sphere_msg = say(&mut o, &mut g, &mut u, "//sphere stone 2");
    assert!(sphere_msg.contains("已完成"), "{sphere_msg}");
    let cyl_msg = say(&mut o, &mut g, &mut u, "//cyl stone 2 2");
    assert!(cyl_msg.contains("已完成"), "{cyl_msg}");
    let pyr_msg = say(&mut o, &mut g, &mut u, "//pyramid stone 2");
    assert!(pyr_msg.contains("已完成"), "{pyr_msg}");

    say(&mut o, &mut g, &mut u, "//pos1 ~ ~6 ~");
    say(&mut o, &mut g, &mut u, "//pos2 ~2 ~8 ~2");
    assert!(say(&mut o, &mut g, &mut u, "//smooth 1").contains("已完成"));
    assert!(say(&mut o, &mut g, &mut u, "//drain 2").contains("已完成"));

    // 带状态方块应被拒绝写入。
    let bad = say(&mut o, &mut g, &mut u, "//set chest_iron");
    assert!(bad.contains("带状态"), "{bad}");
    assert_ne!(g.block(base), Some(id(&g, "base:chest_iron")));

    // 选区权杖与笔刷开关。
    assert!(say(&mut o, &mut g, &mut u, "//wand on").contains("已开启"));
    assert!(say(&mut o, &mut g, &mut u, "//wand off").contains("已关闭"));
    assert!(say(&mut o, &mut g, &mut u, "//brush sphere stone 2").contains("sphere stone 2"));
    assert!(say(&mut o, &mut g, &mut u, "//brush off").contains("已关闭笔刷"));

    // 验证球体确实写入了方块（至少有一格在玩家附近被置为石头）。
    let p = g.player().body.pos;
    let center = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    assert_eq!(g.block(center), Some(stone));
}
