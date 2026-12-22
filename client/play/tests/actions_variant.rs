//! 状态族变体的放置：请求带放置环境编码，单机按编码选出与注册表规则一致的变体。
mod actions_kit;

use actions_kit::Rig;
use mw_play::{Action, Mode};
use mw_world::BlockPos;

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

#[test]
fn placing_a_wall_torch_with_a_placement_code_matches_the_registry_rule() {
    use mw_world::{BlockRegistry, Face, Placement, StateKind};
    let mut rig = Rig::new(Mode::Survival);
    // 默认包里的状态族是火把：手持物放下的是族内第 0 个，真正的变体由点击面决定。
    let (item, base) = (
        "torch".to_owned(),
        rig.game.registry().lookup("base:torch_north").unwrap(),
    );
    assert_eq!(
        rig.game.registry().state(base).map(|s| s.kind),
        Some(StateKind::Mounted)
    );
    rig.inv.inv.set(0, Some(rig.stack(&item, 4)));
    let side = rig.floor.offset([1, 1, 0]);
    let stone = rig.block("base:stone");
    rig.game.set_block(side, stone);
    let mut ctx = Placement {
        horizontal: Face::PosX,
        vertical: None,
        hit_face: Face::PosX,
        hit_y: 0.5,
    };
    ctx = ctx.quantized();
    let want = rig.game.registry().placement(base, &ctx);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(side),
            face: 0,
            hand: 0,
            look: ctx.to_code(),
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(side.offset([1, 0, 0])), Some(want));
    assert_eq!(rig.count(&item), 3, "只扣一件");
}

#[test]
fn placing_onto_a_replaceable_block_uses_the_cell_behind_it_as_the_click() {
    let mut rig = Rig::new(Mode::Survival);
    let tuft = rig.block("base:grass_tuft");
    let stone = rig.block("base:stone");
    rig.inv.inv.set(0, Some(rig.stack("stone", 2)));
    // 草丛长在地面上；点在草丛顶面，点击格是它下面的地面，朝上一格正是草丛所在格。
    let at = rig.floor.offset([1, 1, 0]);
    rig.game.set_block(at, tuft);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(rig.floor.offset([1, 0, 0])),
            face: 2,
            hand: 0,
            look: 0xFF,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(stone));
    assert_eq!(rig.count("stone"), 1);
}

#[test]
fn placing_same_lavender_or_over_torch_is_rejected_without_consuming() {
    let mut rig = Rig::new(Mode::Survival);
    let lavender = rig.block("base:lavender");
    let torch = rig.block("base:torch_floor");
    let floor = rig.floor.offset([1, 0, 0]);
    let at = rig.floor.offset([1, 1, 0]);

    rig.inv.inv.set(0, Some(rig.stack("lavender", 2)));
    rig.game.set_block(at, lavender);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(floor),
            face: 2,
            hand: 0,
            look: 0xFF,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_err(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(lavender));
    assert_eq!(rig.count("lavender"), 2);

    rig.inv.inv.set(0, Some(rig.stack("stone", 2)));
    rig.game.set_block(at, torch);
    let res = rig.act(
        Action::UseBlock {
            pos: pos(floor),
            face: 2,
            hand: 0,
            look: 0xFF,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_err(), "{:?}", res.outcome);
    assert_eq!(rig.game.block(at), Some(torch));
    assert_eq!(rig.count("stone"), 2);
}
