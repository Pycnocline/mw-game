//! 生存挖掘地面掉落与 400 ms 拾取延迟集成测试：覆盖空包、部分容量、满包、近距/远距拾取与创造无掉落。
mod actions_kit;

use actions_kit::Rig;
use mw_play::{Action, Mode};
use mw_world::{BlockPos, AIR};

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

fn fill_bag_except(rig: &mut Rig, item: &str, free: u32) {
    let stone = rig.stack("stone", rig.items.max_stack(rig.id("stone")));
    for i in 0..rig.inv.inv.len() {
        rig.inv.inv.set(i, Some(stone));
    }
    if free > 0 {
        let id = rig.id(item);
        let max = rig.items.max_stack(id);
        rig.inv.inv.set(0, Some(rig.stack(item, max - free)));
    }
}

#[test]
fn survival_break_always_spawns_on_ground_for_empty_partial_and_full_bag() {
    for (label, free) in [("empty", None), ("partial", Some(1)), ("full", Some(0))] {
        let mut rig = Rig::new(Mode::Survival);
        match free {
            None => {}
            Some(n) => fill_bag_except(&mut rig, "plank_slab", n),
        }
        let before = rig.count("plank_slab");
        let at = rig.floor.offset([1, 1, 0]);
        let full_slab = rig.block("base:plank_slab:double");
        rig.game.set_block(at, full_slab).unwrap();

        let res = rig.act(
            Action::Break {
                pos: pos(at),
                face: 0,
            },
            Mode::Survival,
        );
        assert!(res.outcome.is_ok(), "{label}: {:?}", res.outcome);
        assert_eq!(rig.game.block(at), Some(AIR), "{label}");
        assert_eq!(
            rig.count("plank_slab"),
            before,
            "{label}: 破坏当帧背包不增加"
        );

        let drops: Vec<_> = rig.game.loose_items().collect();
        assert_eq!(drops.len(), 1, "{label}");
        assert_eq!(drops[0].item, rig.id("plank_slab").0, "{label}");
        assert_eq!(drops[0].count, 2, "{label}: 双份半砖落在地面");
        assert_eq!(
            (drops[0].pos[0], drops[0].pos[2]),
            (at.x as f32 + 0.5, at.z as f32 + 0.5),
            "{label}"
        );
        assert!(
            (drops[0].pos[1] - (at.y as f32 + 0.5)).abs() < 0.15,
            "{label}"
        );
        assert!(
            drops[0].delay > 0.35 && drops[0].delay <= 0.4 + 1e-4,
            "{label}"
        );

        // 延迟期内不可拾取。
        let id = drops[0].id;
        assert!(rig
            .act(Action::Pickup { drop_id: id }, Mode::Survival)
            .outcome
            .is_err());
        assert_eq!(rig.count("plank_slab"), before, "{label}");

        // 等 400 ms 游戏时间到期。
        rig.run(0.45, 0.05, Mode::Survival);
        match free {
            None => {
                // 玩家离方块 1 米左右，到期后由拾取或手动 Pickup 收入背包。
                if rig.game.loose_items().count() > 0 {
                    let id = rig.game.loose_items().next().unwrap().id;
                    let _ = rig.act(Action::Pickup { drop_id: id }, Mode::Survival);
                }
                assert_eq!(rig.count("plank_slab"), before + 2, "{label}");
                assert_eq!(rig.game.loose_items().count(), 0, "{label}");
            }
            Some(1) => {
                if rig.game.loose_items().map(|d| d.count).sum::<u32>() == 2 {
                    let id = rig.game.loose_items().next().unwrap().id;
                    let _ = rig.act(Action::Pickup { drop_id: id }, Mode::Survival);
                }
                assert_eq!(rig.count("plank_slab"), before + 1, "{label}: 部分容量收 1");
                let rest: Vec<_> = rig.game.loose_items().collect();
                assert_eq!(rest.len(), 1, "{label}");
                assert_eq!(rest[0].count, 1, "{label}: 余量留在原处");
            }
            Some(0) => {
                assert_eq!(rig.count("plank_slab"), before, "{label}: 满包不入包");
                assert_eq!(
                    rig.game.loose_items().map(|d| d.count).sum::<u32>(),
                    2,
                    "{label}"
                );
                // 腾出空间后再拾取。
                rig.inv.inv.set(0, None);
                rig.run(0.1, 0.05, Mode::Survival);
                if rig.game.loose_items().count() > 0 {
                    let id = rig.game.loose_items().next().unwrap().id;
                    let _ = rig.act(Action::Pickup { drop_id: id }, Mode::Survival);
                }
                assert_eq!(rig.count("plank_slab"), 2, "{label}: 腾出空间后收齐");
                assert_eq!(rig.game.loose_items().count(), 0, "{label}");
            }
            Some(_) => unreachable!(),
        }
    }
}

#[test]
fn walking_away_leaves_the_drop_in_the_world_after_delay_expires() {
    let mut rig = Rig::new(Mode::Survival);
    let at = rig.floor.offset([3, 1, 0]);
    rig.game.set_block(at, rig.block("base:dirt")).unwrap();
    let res = rig.act(
        Action::Break {
            pos: pos(at),
            face: 0,
        },
        Mode::Survival,
    );
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.count("dirt"), 0);
    // 等冷却完全过去后，玩家仍在远处（> 拾取与吸附半径），物品应留在世界里。
    rig.run(1.0, 0.05, Mode::Survival);
    assert_eq!(rig.count("dirt"), 0, "远处到期后不得自动入包");
    assert_eq!(rig.game.loose_items().map(|d| d.count).sum::<u32>(), 1);
}
