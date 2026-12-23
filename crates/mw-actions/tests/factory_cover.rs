//! 机器面件贴面、换件与取下：扣件、退件、换件原子性、满包拒绝、触达守卫与账本守恒。
mod basekit;

use basekit::terrain::STONE;
use basekit::*;
use mw_actions::factory::{run_factory, without_terrain, FactoryRequest, FactoryViews};
use mw_mod_factory::{FactoryOp, FactoryRead, Kind, FACTORY_ID};
use mw_runtime::action::Reason::{Consume, Spawn};
use mw_runtime::action::{Pin, Place, Reject, ResKey, Scope};
use std::collections::HashMap;
use std::sync::Arc;

struct CoverFake {
    rev: u64,
    covers: HashMap<([i32; 3], u8), String>,
}

impl FactoryRead for CoverFake {
    fn rev(&self) -> u64 {
        self.rev
    }
    fn room(&self, _kind: Kind, _pos: [i32; 3], _item: &str) -> Option<u32> {
        None
    }
    fn configurable(&self, pos: [i32; 3], spec: &str) -> bool {
        pos == AHEAD && mw_mod_factory::parse_cover(spec).is_some_and(|c| c.face < 6)
    }
    fn cover_at(&self, pos: [i32; 3], face: u8) -> Option<String> {
        self.covers.get(&(pos, face)).cloned()
    }
}

fn world(items: &[(&str, u32)]) -> World {
    let json = r#"{"items":[
        {"key":"stone","name":"石头","category":"block","max_stack":64},
        {"key":"cover_push_t0","name":"推送件0","category":"device","max_stack":64},
        {"key":"cover_push_t1","name":"推送件1","category":"device","max_stack":64},
        {"key":"cover_pump_t2","name":"泵件2","category":"device","max_stack":64},
        {"key":"cover_meter","name":"定量件","category":"device","max_stack":64},
        {"key":"cover_signal","name":"信号件","category":"device","max_stack":64},
        {"key":"cover_switch","name":"开关件","category":"device","max_stack":64},
        {"key":"cover_readout","name":"读数件","category":"device","max_stack":64}
    ]}"#;
    let mut w = World::new();
    w.reg = Arc::new(mw_items::ItemRegistry::from_json(json).unwrap());
    w.players = mw_mod_player::PlayersState::new(w.reg.clone());
    w.join(ME, items);
    w.put_block(AHEAD, STONE);
    w
}

fn req(w: &mut World, pos: [i32; 3], spec: &str) -> FactoryRequest {
    let base = w.request(ME, mw_actions::Action::Pickup { drop_id: 0 });
    FactoryRequest {
        player: ME,
        op: base.op,
        now_ms: base.now_ms,
        seq: base.seq,
        action: FactoryOp {
            kind: Kind::Configure,
            pos,
            item: spec.into(),
            n: 1,
        },
        expect: Vec::new(),
    }
}

fn run(
    w: &World,
    f: &CoverFake,
    r: &FactoryRequest,
) -> Result<mw_actions::Outcome<mw_actions::factory::FactoryStages>, Reject> {
    let views = FactoryViews {
        base: w.views(),
        factory: f,
        seat: None,
    };
    run_factory(&views, r)
}

#[test]
fn attaching_consumes_one_matching_cover_and_books_it() {
    let cases = [
        ("cover:0:push:pull:1:stone", "cover_push_t1"),
        ("cover:2:pump:push:2", "cover_pump_t2"),
        ("cover:4:meter:push:keep:8:stone", "cover_meter"),
        ("cover:1:signal:stock", "cover_signal"),
        ("cover:3:switch:5", "cover_switch"),
        ("cover:5:readout", "cover_readout"),
    ];
    for (spec, item) in cases {
        let mut w = world(&[(item, 2)]);
        let f = CoverFake {
            rev: 1,
            covers: HashMap::new(),
        };
        let r = req(&mut w, AHEAD, spec);
        let out = run(&w, &f, &r).unwrap_or_else(|e| panic!("{spec}: {e:?}"));
        let key = ResKey::plain(item);
        assert_eq!(
            out.ledger.0,
            [
                (key.clone(), Place::Inventory(ME), -1),
                (key, Place::Burn(Consume), 1),
            ],
            "{spec}"
        );
        assert!(out.ledger.check_conservation(&[Consume, Spawn]).is_ok());
        assert_eq!(out.stages.factory.ops().len(), 1);
        mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
        assert_eq!(w.count_in_inv(ME, item), 1, "{spec}");
    }
}

#[test]
fn attaching_without_the_cover_item_is_refused() {
    let mut w = world(&[("cover_push_t0", 1)]);
    let f = CoverFake {
        rev: 1,
        covers: HashMap::new(),
    };
    let before = w.digest();
    let r = req(&mut w, AHEAD, "cover:0:push:push:1:stone");
    assert!(run(&w, &f, &r).is_err());
    assert_eq!(w.digest(), before);
}

#[test]
fn removing_refunds_the_mounted_cover_and_refuses_when_bag_is_full() {
    let mut w = world(&[]);
    let f = CoverFake {
        rev: 2,
        covers: [((AHEAD, 2), "cover_meter".into())].into(),
    };
    let r = req(&mut w, AHEAD, "cover:2:off");
    let out = run(&w, &f, &r).unwrap();
    let key = ResKey::plain("cover_meter");
    assert_eq!(
        out.ledger.0,
        [
            (key.clone(), Place::Mint(Spawn), -1),
            (key, Place::Inventory(ME), 1),
        ]
    );
    assert!(out.ledger.check_conservation(&[Consume, Spawn]).is_ok());
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.count_in_inv(ME, "cover_meter"), 1);

    let mut full = world(&[]);
    full.fill_inventory(ME, 0, 0);
    let before = full.digest();
    let r = req(&mut full, AHEAD, "cover:2:off");
    assert!(matches!(run(&full, &f, &r), Err(Reject::NoSpace { .. })));
    assert_eq!(full.digest(), before);
}

#[test]
fn replacing_refunds_the_old_cover_and_takes_the_new_cover() {
    let mut w = world(&[("cover_push_t1", 1)]);
    let f = CoverFake {
        rev: 3,
        covers: [((AHEAD, 0), "cover_push_t0".into())].into(),
    };
    let r = req(&mut w, AHEAD, "cover:0:push:push:1:stone");
    let out = run(&w, &f, &r).unwrap();
    let old = ResKey::plain("cover_push_t0");
    let new = ResKey::plain("cover_push_t1");
    assert_eq!(
        out.ledger.0,
        [
            (old.clone(), Place::Mint(Spawn), -1),
            (old, Place::Inventory(ME), 1),
            (new.clone(), Place::Inventory(ME), -1),
            (new, Place::Burn(Consume), 1),
        ]
    );
    assert!(out.ledger.check_conservation(&[Consume, Spawn]).is_ok());
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.count_in_inv(ME, "cover_push_t0"), 1);
    assert_eq!(w.count_in_inv(ME, "cover_push_t1"), 0);

    // 缺少新件时整条拒绝，旧件不退还。
    let mut missing = world(&[]);
    let before = missing.digest();
    let r = req(&mut missing, AHEAD, "cover:0:meter:push:keep:4:stone");
    assert!(run(&missing, &f, &r).is_err());
    assert_eq!(missing.digest(), before);
}

#[test]
fn reconfiguring_the_same_cover_leaves_the_bag_untouched() {
    let mut w = world(&[]);
    w.fill_inventory(ME, 0, 0);
    let f = CoverFake {
        rev: 4,
        covers: [((AHEAD, 0), "cover_push_t1".into())].into(),
    };
    let before = w.digest();
    let r = req(&mut w, AHEAD, "cover:0:push:pull:1:stone");
    let out = run(&w, &f, &r).unwrap();
    assert!(out.ledger.0.is_empty());
    assert_eq!(out.stages.factory.ops().len(), 1);
    assert!(out
        .pins
        .iter()
        .any(|p| p.scope == Scope::whole(FACTORY_ID) && p.rev == 4));
    assert!(out.pins.iter().any(|p| p.scope == mw_mod_player::scope(ME)));
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.digest(), before);
}

#[test]
fn cover_configure_enforces_reach_terrain_and_quantity() {
    assert!(!without_terrain(
        Kind::Configure,
        AHEAD,
        "cover:0:push:push:1:stone"
    ));
    let mut w = world(&[("cover_push_t1", 2)]);
    let f = CoverFake {
        rev: 1,
        covers: HashMap::new(),
    };
    let far = [0, 65, 40];
    w.put_block(far, STONE);
    let r = req(&mut w, far, "cover:0:push:push:1:stone");
    assert!(run(&w, &f, &r).is_err());

    let mut bad_n = req(&mut w, AHEAD, "cover:0:push:push:1:stone");
    bad_n.action.n = 2;
    assert!(run(&w, &f, &bad_n).is_err());

    let mut bad_spec = req(&mut w, AHEAD, "cover:0:bogus");
    bad_spec.expect = vec![Pin {
        scope: Scope::whole(FACTORY_ID),
        rev: 1,
    }];
    assert!(run(&w, &f, &bad_spec).is_err());
    assert_eq!(w.count_in_inv(ME, "cover_push_t1"), 2);
}

#[test]
fn creative_mode_does_not_change_bag_when_editing_covers() {
    let mut w = world(&[]);
    w.go_creative(ME, &[]);
    let f = CoverFake {
        rev: 1,
        covers: HashMap::new(),
    };
    let r = req(&mut w, AHEAD, "cover:0:push:push:1:stone");
    let out = run(&w, &f, &r).unwrap();
    assert!(out.ledger.0.is_empty());
    assert_eq!(out.stages.factory.ops().len(), 1);
}
