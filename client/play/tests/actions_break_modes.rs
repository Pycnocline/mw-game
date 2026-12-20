//! 挖掘的两种特殊方式：只拆除不产出、掉落落地。
mod actions_kit;

use actions_kit::Rig;
use mw_play::{Action, Mode};
use mw_world::AIR;

fn dig(at: mw_world::BlockPos, face: u8) -> Action {
    Action::Break {
        pos: [at.x, at.y, at.z],
        face,
    }
}

#[test]
fn removal_only_takes_the_block_without_a_drop_or_the_right_tool() {
    let mut rig = Rig::new(Mode::Survival);
    let stone = rig.block("base:stone");
    let at = rig.floor.offset([1, 1, 0]);
    rig.game.set_block(at, stone);
    let res = rig.act(dig(at, mw_play::BREAK_NO_DROP), Mode::Survival);
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(AIR));
    assert_eq!(rig.count("cobble"), 0);
    assert_eq!(rig.game.loose_items().count(), 0);
}

#[test]
fn ground_mode_drops_the_item_where_the_block_was() {
    let mut rig = Rig::new(Mode::Survival);
    let dirt = rig.block("base:dirt");
    let at = rig.floor.offset([1, 1, 0]);
    rig.game.set_block(at, dirt);
    let res = rig.act(dig(at, mw_play::BREAK_TO_GROUND), Mode::Survival);
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(AIR));
    assert_eq!(rig.count("dirt"), 0, "不进背包");
    assert_eq!(rig.game.loose_items().count(), 1, "落在地上");
}
