//! 两块同种半砖叠成整格，拆掉拿回两块。
mod actions_kit;

use actions_kit::Rig;
use mw_play::{Action, Mode};
use mw_world::BlockPos;

const UP: u8 = 2;

fn place(rig: &mut Rig, click: BlockPos, face: u8) -> bool {
    let res = rig.act(
        Action::UseBlock {
            pos: [click.x, click.y, click.z],
            face,
            hand: 0,
            look: mw_actions::LOOK_NONE,
        },
        Mode::Survival,
    );
    res.outcome.is_ok()
}

#[test]
fn a_second_slab_fills_the_cell_and_breaking_returns_both() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.inv.set(0, Some(rig.stack("plank_slab", 3)));
    let floor = rig.floor.offset([1, 0, 0]);
    let cell = floor.offset([0, 1, 0]);
    assert!(place(&mut rig, floor, UP));
    assert_eq!(rig.game.block(cell), Some(rig.block("base:plank_slab")));
    // 点半砖朝上的面：叠在原格，不放到上面那一格。
    assert!(place(&mut rig, cell, UP));
    let full = rig.block("base:plank_slab:double");
    assert_eq!(rig.game.block(cell), Some(full));
    assert_eq!(rig.game.block(cell.offset([0, 1, 0])), Some(mw_world::AIR));
    assert_eq!(rig.count("plank_slab"), 1);
    let res = rig.act(
        Action::Break {
            pos: [cell.x, cell.y, cell.z],
            face: 0,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(
        rig.count("plank_slab"),
        1,
        "双份半砖先掉在方块位置，不直接进背包"
    );
    let drops: Vec<_> = rig.game.loose_items().collect();
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].item, rig.id("plank_slab").0);
    assert_eq!(drops[0].count, 2);
    assert_eq!(
        (drops[0].pos[0], drops[0].pos[2]),
        (cell.x as f32 + 0.5, cell.z as f32 + 0.5)
    );
    assert!((drops[0].pos[1] - (cell.y as f32 + 0.5)).abs() < 0.15);
    assert!(drops[0].delay > 0.35 && drops[0].delay <= 0.4 + 1e-4);
    let id = drops[0].id;
    rig.run(0.5, 0.05, Mode::Survival);
    if rig.game.loose_items().count() > 0 {
        let picked = rig.act(Action::Pickup { drop_id: id }, Mode::Survival);
        assert!(picked.outcome.is_ok(), "{:?}", picked.outcome);
    }
    assert_eq!(rig.count("plank_slab"), 3);
    assert_eq!(rig.game.loose_items().count(), 0);
}
