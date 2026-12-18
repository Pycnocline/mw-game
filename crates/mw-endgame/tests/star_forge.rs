//! 终局 02 设计篇的验收样例。
use mw_endgame::star_core::*;
use mw_endgame::star_forge::*;
use mw_endgame::star_upgrades::*;

const R8000: Recipe = Recipe {
    temp: 8_000,
    time_ms: 30_000,
};

fn forge(bays: &[Bay], level: u8) -> Forge {
    let mut f = Forge::new(bays);
    f.core.feed(100_000);
    f.core.ignite(level, &Perks::default()).unwrap();
    f
}

fn run_order(level: u8) -> (Option<Blocked>, u32, u64) {
    let mut f = forge(&[Bay::Smelt], level);
    let before = f.core.stock();
    f.order(0, 64, R8000);
    let b = f.blocked(0);
    let mut t = 0;
    while b.is_none() && f.chambers[0].order.as_ref().unwrap().done < 64 {
        f.advance(1_000);
        t += 1;
    }
    (b, t, before - f.core.stock())
}

#[test]
fn burn_level_tradeoff() {
    assert_eq!(run_order(1).0, Some(Blocked::Cold { short_deg: 1_000 }));
    let (b, t, fuel) = run_order(2);
    assert_eq!((b, t, fuel), (None, 240, 160));
    let (_, t, fuel) = run_order(4);
    assert_eq!((t, fuel), (120, 320));
}

#[test]
fn shared_core() {
    let mut f = forge(&[Bay::Smelt, Bay::Smelt], 2);
    let before = f.core.stock();
    f.order(0, 64, R8000);
    f.order(1, 64, R8000);
    f.advance(240_000);
    assert!(f
        .chambers
        .iter()
        .all(|c| c.order.as_ref().unwrap().done == 64));
    assert_eq!(before - f.core.stock(), 160);
}

#[test]
fn temperature_gate() {
    let r = Recipe {
        temp: 12_000,
        time_ms: 30_000,
    };
    let mut f = forge(&[Bay::Smelt], 3);
    f.order(0, 1, r);
    assert_eq!(f.blocked(0), Some(Blocked::Cold { short_deg: 1_000 }));
    let mut f = forge(&[Bay::Smelt], 4);
    f.order(0, 1, r);
    assert_eq!(f.blocked(0), None);
    let mut f = forge(&[Bay::Plasma], 2);
    f.order(0, 1, R8000);
    assert_eq!(f.blocked(0), Some(Blocked::NeedLevel(3)));
}

#[test]
fn mid_run_level_change() {
    let mut f = forge(&[Bay::Smelt], 2);
    let before = f.core.stock();
    f.order(0, 64, R8000);
    f.advance(10_000);
    assert!(f.core.set_level(4));
    f.fill();
    assert_eq!(f.chambers[0].order.as_ref().unwrap().running.len(), 16);
    f.advance(120_000);
    let o = f.chambers[0].order.as_ref().unwrap();
    assert_eq!((o.done, o.waiting, o.running.len()), (64, 0, 0));
    // 最后一批在第 130 秒完成，所以恰好走完。
    assert_eq!(before - f.core.stock(), 326);
    assert_eq!(f.core.acc(), 4_000_000);
}

#[test]
fn stardust_points() {
    let mut f = forge(&[], 2);
    f.advance(3_750_000);
    let p = Perks::default();
    assert_eq!(f.core.burned(), 2_500);
    assert_eq!(f.core.points_earned(&p), 2);
    assert_eq!(f.core.to_next(&p).0, 500);
}

#[test]
fn out_of_fuel_stops_and_relight_costs() {
    let mut f = Forge::new(&[Bay::Smelt]);
    f.core.feed(100);
    f.core.ignite(1, &Perks::default()).unwrap();
    assert_eq!(f.core.stock(), 0);
    f.core.feed(2);
    f.order(
        0,
        1,
        Recipe {
            temp: 7_000,
            time_ms: 60_000,
        },
    );
    f.advance(60_000);
    assert!(!f.core.lit());
    assert_eq!(f.core.stock(), 0);
    assert_eq!(
        f.core.ignite(1, &Perks::default()),
        Err(IgniteError::NeedFuel { missing: 100 })
    );
}

#[test]
fn upgrades_and_save() {
    let mut t = Tree::default();
    assert_eq!(
        t.buy(Node::CycleCut2, 35),
        Err(BuyError::NeedNode(Node::CycleCut1))
    );
    assert_eq!(
        t.buy(Node::CycleCut1, 1),
        Err(BuyError::Points { missing: 1 })
    );
    assert_eq!(
        t.buy(Node::MarkBoost, 35),
        Err(BuyError::NeedBranchPoints(3))
    );
    t.buy(Node::CycleCut1, 35).unwrap();
    t.buy(Node::CycleCut2, 35).unwrap();
    t.buy(Node::FuelSaving1, 35).unwrap();
    t.buy(Node::IgniteSaving, 35).unwrap();
    t.buy(Node::MarkBoost, 35).unwrap();
    assert_eq!(
        t.buy(Node::PlasmaParallel, 35),
        Err(BuyError::NeedPlasmaBay)
    );
    let p = t.perks();
    assert_eq!(
        (p.cycle_cut_pct, p.fuel_saving_pct, p.fuel_per_point()),
        (20, 5, 800)
    );
    assert!(!t.reset(false) && t.spent() == 12);
    assert!(t.reset(true) && t.spent() == 0);
    // 批时长缩减 20%：30 秒变 24 秒。
    let mut f = forge(&[Bay::Smelt], 2);
    f.perks = Perks {
        cycle_cut_pct: 20,
        ..Perks::default()
    };
    f.order(0, 1, R8000);
    assert_eq!(f.chambers[0].order.as_ref().unwrap().running, vec![24_000]);
}
