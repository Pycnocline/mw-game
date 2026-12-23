//! 工厂窗口操作：放入、加燃料、取走的件数截断、账平衡、触达与整条拒绝。
mod basekit;

use basekit::terrain::STONE;
use basekit::*;
use mw_actions::factory::{run_factory, FactoryRequest, FactoryViews};
use mw_mod_factory::{FactoryOp, FactoryRead, Kind, FACTORY_ID};
use mw_runtime::action::{Pin, Place, Reject, ResKey, Scope};

/// 假机器：只认 `AHEAD` 处的一台，输入口空位、输出口库存、油箱空位各一个数。
struct Fake {
    rev: u64,
    input_room: u32,
    output: u32,
    fuel_room: u32,
    input_held: u32,
}

impl FactoryRead for Fake {
    fn rev(&self) -> u64 {
        self.rev
    }
    fn room(&self, kind: Kind, pos: [i32; 3], _item: &str) -> Option<u32> {
        (pos == AHEAD).then_some(match kind {
            Kind::Insert => self.input_room,
            Kind::Take => self.output,
            Kind::Fuel => self.fuel_room,
            Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade => 0,
            Kind::Withdraw => self.input_held,
        })
    }
    fn route_desk(&self, pos: [i32; 3]) -> bool {
        pos == AHEAD
    }
    fn offers(&self, pos: [i32; 3], recipe: Option<u32>) -> bool {
        pos == AHEAD && recipe.is_none_or(|id| id == 4)
    }
}

fn fake() -> Fake {
    Fake {
        rev: 3,
        input_room: 6,
        output: 5,
        fuel_room: 2,
        input_held: 4,
    }
}

fn req(w: &mut World, kind: Kind, pos: [i32; 3], n: u32) -> FactoryRequest {
    let base = w.request(ME, mw_actions::Action::Pickup { drop_id: 0 });
    FactoryRequest {
        player: ME,
        op: base.op,
        now_ms: base.now_ms,
        seq: base.seq,
        action: FactoryOp {
            kind,
            pos,
            item: "stone".into(),
            n,
        },
        expect: Vec::new(),
    }
}

fn run(
    w: &World,
    f: &Fake,
    r: &FactoryRequest,
) -> Result<mw_actions::Outcome<mw_actions::factory::FactoryStages>, Reject> {
    let views = FactoryViews {
        base: w.views(),
        factory: f,
        seat: None,
    };
    run_factory(&views, r)
}

fn ready() -> World {
    let mut w = World::new();
    w.join(ME, &[("stone", 10)]);
    w.put_block(AHEAD, STONE);
    w
}

#[test]
fn insert_is_cut_to_machine_room_and_the_books_balance() {
    let mut w = ready();
    let f = fake();
    let r = req(&mut w, Kind::Insert, AHEAD, 9);
    let out = run(&w, &f, &r).unwrap();
    let (key, machine) = (ResKey::plain("stone"), Place::Machine(AHEAD));
    assert!(
        out.ledger.0.contains(&(key, machine, 6)),
        "{:?}",
        out.ledger
    );
    assert!(out.ledger.check_conservation(&[]).is_ok());
    assert_eq!(out.stages.factory.ops().len(), 1);
    assert_eq!(out.stages.factory.ops()[0].op.n, 6);
    let mut expect = vec![17];
    expect.extend(6u32.to_le_bytes());
    expect.extend(4u64.to_le_bytes());
    assert_eq!(out.output, expect, "件数与提交后修订");
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.count_in_inv(ME, "stone"), 4);
}

#[test]
fn insert_is_also_cut_to_what_the_player_holds() {
    let mut w = World::new();
    w.join(ME, &[("stone", 3)]);
    w.put_block(AHEAD, STONE);
    let f = fake();
    let r = req(&mut w, Kind::Insert, AHEAD, 9);
    let out = run(&w, &f, &r).unwrap();
    assert_eq!(out.stages.factory.ops()[0].op.n, 3);
    assert!(out.ledger.check_conservation(&[]).is_ok());
}

#[test]
fn fuel_uses_the_tank_room() {
    let mut w = ready();
    let f = fake();
    let r = req(&mut w, Kind::Fuel, AHEAD, 9);
    let out = run(&w, &f, &r).unwrap();
    assert_eq!(out.stages.factory.ops()[0].op.n, 2);
}

#[test]
fn take_moves_the_output_into_the_inventory() {
    let mut w = ready();
    let f = fake();
    let r = req(&mut w, Kind::Take, AHEAD, 9);
    let out = run(&w, &f, &r).unwrap();
    let (key, machine) = (ResKey::plain("stone"), Place::Machine(AHEAD));
    assert!(
        out.ledger.0.contains(&(key, machine, -5)),
        "{:?}",
        out.ledger
    );
    assert!(out.ledger.check_conservation(&[]).is_ok());
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.count_in_inv(ME, "stone"), 15);
}

#[test]
fn take_into_a_full_inventory_is_refused_whole() {
    let mut w = ready();
    w.fill_inventory(ME, 0, 0);
    let f = fake();
    let before = w.digest();
    let r = req(&mut w, Kind::Take, AHEAD, 5);
    assert!(run(&w, &f, &r).is_err());
    assert_eq!(w.digest(), before);
}

#[test]
fn far_missing_and_stale_requests_are_refused() {
    let mut w = ready();
    let f = fake();
    let far = [0, 65, 40];
    w.put_block(far, STONE);
    let r = req(&mut w, Kind::Insert, far, 1);
    assert!(run(&w, &f, &r).is_err(), "超出触达");
    let nothing = [0, 65, 1];
    w.put_block(nothing, STONE);
    let r = req(&mut w, Kind::Insert, nothing, 1);
    assert_eq!(
        run(&w, &f, &r).unwrap_err(),
        Reject::Missing,
        "那里没有机器"
    );
    let mut w = ready();
    let mut r = req(&mut w, Kind::Insert, AHEAD, 1);
    r.expect = vec![Pin {
        scope: Scope::whole(FACTORY_ID),
        rev: 2,
    }];
    let err = run(&w, &f, &r).unwrap_err();
    assert!(matches!(err, Reject::Stale { .. }), "{err:?}");
}

#[test]
fn choosing_a_recipe_leaves_the_inventory_and_the_books_alone() {
    let mut w = ready();
    let f = fake();
    let mut r = req(&mut w, Kind::Choose, AHEAD, 1);
    r.action.item = "recipe:4".into();
    let out = run(&w, &f, &r).unwrap();
    assert!(out.ledger.0.is_empty());
    assert_eq!(out.stages.factory.ops().len(), 1);
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.count_in_inv(ME, "stone"), 10, "背包原样");
    r.action.item = "recipe:5".into();
    assert!(run(&w, &f, &r).is_err(), "机器不做的配方被拒");
}

#[test]
fn withdraw_returns_the_input_stock_to_the_inventory_and_books_it_out() {
    let mut w = ready();
    let f = fake();
    let r = req(&mut w, Kind::Withdraw, AHEAD, 9);
    let out = run(&w, &f, &r).unwrap();
    let (key, machine) = (ResKey::plain("stone"), Place::Machine(AHEAD));
    assert!(
        out.ledger.0.contains(&(key, machine, -4)),
        "{:?}",
        out.ledger
    );
    assert!(out.ledger.check_conservation(&[]).is_ok());
    mw_mod_player::commit(&mut w.players, out.stages.base.player, r.now_ms);
    assert_eq!(w.count_in_inv(ME, "stone"), 14);
}

#[test]
fn binding_books_one_original_and_one_replacement_and_pins_both_domains() {
    use mw_runtime::action::Reason::{Consume, Spawn};
    const TOOL: &str = "route_remote_orderer";
    let mut w = World::new();
    let items = r#"{"items":[{"key":"route_remote_orderer","name":"请求器","category":"tool","max_stack":64}]}"#;
    w.reg = std::sync::Arc::new(mw_items::ItemRegistry::from_json(items).unwrap());
    w.players = mw_mod_player::PlayersState::new(w.reg.clone());
    w.join(ME, &[(TOOL, 3)]);
    w.put_block(AHEAD, STONE);
    let mut r = req(&mut w, Kind::Configure, AHEAD, 1);
    r.action.item = "remote:bind".into();
    let out = run(&w, &fake(), &r).unwrap();
    let old = ResKey::plain(TOOL);
    // AHEAD = (0,65,2) 的三个小端 i32。
    let new = ResKey::new(
        TOOL,
        vec![(
            "route.desk".into(),
            vec![0, 0, 0, 0, 65, 0, 0, 0, 2, 0, 0, 0],
        )],
    );
    assert_eq!(
        out.ledger.0,
        [
            (old.clone(), Place::Inventory(ME), -1),
            (old, Place::Burn(Consume), 1),
            (new.clone(), Place::Mint(Spawn), -1),
            (new, Place::Inventory(ME), 1),
        ]
    );
    assert!(out.ledger.check_conservation(&[Consume, Spawn]).is_ok());
    assert!(out.stages.factory.ops().is_empty());
    assert!(out
        .pins
        .iter()
        .any(|p| p.scope == Scope::whole(FACTORY_ID) && p.rev == 3));
    assert!(out.pins.iter().any(|p| p.scope == mw_mod_player::scope(ME)));
    r.action.n = 2;
    assert!(run(&w, &fake(), &r).is_err());
    r.action.n = 1;
    r.expect.push(Pin {
        scope: Scope::whole(FACTORY_ID),
        rev: 2,
    });
    assert!(run(&w, &fake(), &r).is_err());
}

#[test]
fn only_handheld_frequency_operations_and_remote_orders_skip_terrain() {
    use mw_actions::factory::without_terrain;
    use mw_mod_factory::frequency::HAND;
    assert!(without_terrain(Kind::Configure, HAND, "freq:open:7"));
    assert!(without_terrain(
        Kind::Configure,
        AHEAD,
        "remote:order:dirt:2"
    ));
    assert!(!without_terrain(
        Kind::Configure,
        AHEAD,
        "freq:put:7:dirt:1"
    ));
    assert!(!without_terrain(Kind::Configure, AHEAD, "remote:bind"));
    assert!(!without_terrain(Kind::Configure, HAND, "disk:load"));
    assert!(!without_terrain(Kind::Insert, HAND, "freq:open:7"));
}
