//! 环上的箱子：放下、打开、存进去、连箱子一起挖走。
use super::rig::Client;
use super::{fetch, run, still, wait};
use mw_items::ItemStack;
use mw_net::SessionCmd;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 按一下右键。
pub(super) fn click(c: &mut Client) {
    c.frame(&FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    });
    c.frame(&FrameInput::default());
}

fn held(c: &Client) -> Option<ItemStack> {
    c.bag.held()
}

/// 背包空着、低头看着 `floor` 时，在它上面放个箱子，存五块圆石，再连箱子挖走。
pub(super) fn store_and_dig(pair: &mut [Client; 2], space: u32, floor: BlockPos) {
    assert!(held(&pair[0]).is_none());
    pair[0].session.send_server_command("/give chest 1");
    run(pair, "箱子到手", 10, still, |p| held(&p[0]).is_some());
    click(&mut pair[0]);
    let at = floor.offset([0, 1, 0]);
    let chest = pair[0].game.registry().lookup("base:chest");
    run(pair, "两边都看到箱子", 10, still, |pair| {
        pair.iter().all(|c| c.cell(space, at) == chest)
    });
    wait(pair, 3);
    assert_eq!(pair[1].cell(space, at), chest, "服务端没认");
    assert!(held(&pair[0]).is_none(), "没扣箱子");

    pair[0].session.send_server_command("/give cobble 8");
    run(pair, "圆石到手", 10, still, |p| held(&p[0]).is_some());
    let cobble = held(&pair[0]).unwrap().item;
    click(&mut pair[0]);
    let open = pair[0].opened.expect("右键打开箱子");
    run(pair, "箱子内容到了", 10, still, |p| {
        p[0].inside(open) == Some(0)
    });
    pair[0].session.send(SessionCmd::Container {
        pos: [open.x, open.y, open.z],
        kind: 1,
        slot: 0,
        count: 5,
        expect_rev: 0,
    });
    run(pair, "存进五块", 10, still, |p| {
        p[0].look_inside(open);
        p[0].inside(open) == Some(5) && held(&p[0]).map(|s| s.count) == Some(3)
    });

    let dig = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    run(
        pair,
        "挖走箱子",
        60,
        |_| dig,
        |pair| pair.iter().all(|c| c.cell(space, at) == Some(AIR)),
    );
    fetch(pair, "里面的也到手", at, |c| {
        c.bag.inv.count(cobble) == 8
    });
}
