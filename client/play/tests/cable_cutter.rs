#![cfg(feature = "factory")]
//! 单机线缆钳：右键电缆拆掉那一格、电缆回到背包、两侧断开；手持别的东西没有效果。

mod kit;
use kit::aim_down;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 两端各外一格的接点是否经电缆相连。
fn connected(g: &mut VoxelGame, a: BlockPos, b: BlockPos) -> bool {
    let cables = &g.industry().expect("工厂线").shop.factory.cables;
    let net = cables.network(&[a, b]);
    let mut seen = vec![false; net.nodes];
    let mut todo = vec![net.attach[&a]];
    while let Some(n) = todo.pop() {
        if std::mem::replace(&mut seen[n], true) {
            continue;
        }
        for link in &net.links {
            if link.a == n {
                todo.push(link.b);
            } else if link.b == n {
                todo.push(link.a);
            }
        }
    }
    seen[net.attach[&b]]
}

/// 脚下放三格电缆，手持 `tool` 右键中间一格。返回（中间格是否清空，两侧是否相连，背包里的电缆数）。
fn use_on_cable(tool: &str) -> (bool, bool, u32) {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let held = items.id(tool).expect("物品表里有这件东西");
    *inv.inv.slot_mut(0) = Some(ItemStack::new(held, 1));
    let cable = items.id("cable_t0").unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_down(&mut g, &mut s);
    let id = g.registry().lookup("base:cable_t0").unwrap();
    for dx in -1..=1 {
        g.set_block(at.offset([dx, 0, 0]), id);
    }
    let (west, east) = (at.offset([-2, 0, 0]), at.offset([2, 0, 0]));
    let out = g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let hit = out.target.expect("瞄着电缆").cell;
    assert_eq!(BlockPos::new(hit.x, hit.y, hit.z), at);
    assert!(connected(&mut g, west, east), "拆之前是一条线");
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, &mut s);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    // 电缆先落在原处，过了拾取延迟才进背包；别的工具什么都不掉，等满也还是零。
    for _ in 0..60 {
        if s.inv.inv.count(cable) > 0 {
            break;
        }
        g.frame_with(&FrameInput::default(), 0.05, &mut s);
    }
    let gained = s.inv.inv.count(cable);
    let cleared = g.block(at) == Some(AIR);
    (cleared, connected(&mut g, west, east), gained)
}

#[test]
fn cutter_removes_the_cable_and_splits_the_line() {
    assert_eq!(use_on_cable("cable_cutter"), (true, false, 1));
}

#[test]
fn other_items_do_nothing_to_a_cable() {
    assert_eq!(use_on_cable("labeler"), (false, true, 0));
}
