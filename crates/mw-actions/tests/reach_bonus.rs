//! 佩戴加距离饰品后，门、床、工厂窗口与同频箱操作在 5.0..=7.0m 放行，未佩戴或超距时拒绝。
mod lifekit;

use lifekit::terrain::{BED, DOOR_LC, DOOR_UC, STONE};
use lifekit::*;
use mw_actions::factory::{run_factory, FactoryRequest, FactoryViews};
use mw_actions::life::LifeAction;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_factory::{FactoryOp, FactoryRead, Kind};
use mw_mod_player::PlayersState;
use mw_runtime::action::Reject;
use std::sync::Arc;

const CHARM_SLOT: usize = 5;
/// 眼位 `[0.5, 65.62, 0.5]` 到 `[0, 65, 7]` 最近点距离为 6.5m（5.0 < 6.5 <= 7.0）。
const EXTENDED: [i32; 3] = [0, 65, 7];
/// 眼位到 `[0, 65, 8]` 最近点距离为 7.5m（超出佩戴后的 7.0m）。
const TOO_FAR: [i32; 3] = [0, 65, 8];

const ITEMS: &str = r#"{"items":[
 {"key":"stone","name":"石头","category":"block","max_stack":64},
 {"key":"charm_reach","name":"远伸护符","category":"other","max_stack":1}
]}"#;

struct FakeFactory {
    target: [i32; 3],
}

impl FactoryRead for FakeFactory {
    fn rev(&self) -> u64 {
        1
    }
    fn room(&self, kind: Kind, pos: [i32; 3], _item: &str) -> Option<u32> {
        (pos == self.target && kind == Kind::Insert).then_some(4)
    }
    fn frequency_chest(&self, id: u32) -> bool {
        id == STONE.0
    }
    fn frequency(&self, visit: mw_mod_factory::frequency::Visit<'_>) -> Option<u8> {
        (visit.pos == self.target).then_some(0)
    }
}

fn world_with_charm() -> World {
    let mut w = World::new();
    let reg = Arc::new(ItemRegistry::from_json(ITEMS).unwrap());
    let mut players = PlayersState::new(reg.clone());
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival
        .inv
        .set(0, Some(ItemStack::new(reg.id("stone").unwrap(), 4)));
    players.insert(ME, core, 0);
    w.reg = reg;
    w.players = players;
    w
}

fn wear_reach_charm(w: &mut World) {
    let mut core = w.players.core(ME).unwrap().clone();
    let charm = w.reg.id("charm_reach").unwrap();
    core.survival
        .trinkets
        .set(CHARM_SLOT, Some(ItemStack::new(charm, 1)));
    w.players.insert(ME, core, 0);
}

fn factory_req(pos: [i32; 3], kind: Kind, item: &str, n: u32) -> FactoryRequest {
    FactoryRequest {
        player: ME,
        op: 1,
        now_ms: 1000,
        seq: 1,
        action: FactoryOp {
            kind,
            pos,
            item: item.into(),
            n,
        },
        expect: Vec::new(),
    }
}

#[test]
fn door_and_sleep_honor_reach_charm() {
    for target in [EXTENDED, TOO_FAR] {
        let mut w = world_with_charm();
        w.put_block(target, DOOR_LC);
        w.put_block([target[0], target[1] + 1, target[2]], DOOR_UC);
        let door = w.request(ME, LifeAction::Door { lower: target });
        assert_eq!(w.check(&door).unwrap_err(), Reject::OutOfReach);

        wear_reach_charm(&mut w);
        if target == EXTENDED {
            assert_eq!(w.check(&door).map(|_| ()), Ok(()));
        } else {
            assert_eq!(w.check(&door).unwrap_err(), Reject::OutOfReach);
        }

        let mut w = world_with_charm();
        w.put_block(target, BED);
        let sleep = w.request(
            ME,
            LifeAction::Sleep {
                bed: target,
                all_asleep: false,
            },
        );
        assert_eq!(w.check(&sleep).unwrap_err(), Reject::OutOfReach);

        wear_reach_charm(&mut w);
        if target == EXTENDED {
            assert_eq!(w.check(&sleep).map(|_| ()), Ok(()));
        } else {
            assert_eq!(w.check(&sleep).unwrap_err(), Reject::OutOfReach);
        }
    }
}

#[test]
fn factory_and_frequency_chest_honor_reach_charm() {
    let mut w = world_with_charm();
    w.put_block(EXTENDED, STONE);
    w.put_block(TOO_FAR, STONE);

    let run_at = |w: &World, target: [i32; 3], req: &FactoryRequest| {
        let factory = FakeFactory { target };
        let fv = FactoryViews {
            base: w.views().base,
            factory: &factory,
            seat: None,
        };
        run_factory(&fv, req)
    };

    // 普通机器窗口
    let req_ext = factory_req(EXTENDED, Kind::Insert, "stone", 1);
    let req_far = factory_req(TOO_FAR, Kind::Insert, "stone", 1);
    assert_eq!(
        run_at(&w, EXTENDED, &req_ext).unwrap_err(),
        Reject::OutOfReach
    );

    // 同频实体箱
    let freq_ext = factory_req(EXTENDED, Kind::Configure, "freq:pair:7", 1);
    assert_eq!(
        run_at(&w, EXTENDED, &freq_ext).unwrap_err(),
        Reject::OutOfReach
    );

    wear_reach_charm(&mut w);
    assert_eq!(run_at(&w, EXTENDED, &req_ext).map(|_| ()), Ok(()));
    assert_eq!(run_at(&w, EXTENDED, &freq_ext).map(|_| ()), Ok(()));
    assert_eq!(
        run_at(&w, TOO_FAR, &req_far).unwrap_err(),
        Reject::OutOfReach
    );
}
