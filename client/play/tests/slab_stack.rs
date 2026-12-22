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
    assert_eq!(rig.count("plank_slab"), 3);
}
