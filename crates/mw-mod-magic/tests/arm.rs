//! 注谐机械臂站点的契约：每件 500 毫秒，料齐后按主材、副材顺序摆上，再启动。

use mw_mod_magic::{ArmView, InfusionArm};
use mw_runtime::sites::craft_link::BesideChest;
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::supply_link::{Hand, Hands};
use mw_runtime::sites::Site;

fn ready() -> InfusionArm {
    let mut a = InfusionArm::place(&[]).unwrap();
    a.edit("next", &[]).unwrap(); // 第一种配方：共振晶
    a.edit("power", &["1"]).unwrap();
    a
}

#[test]
fn idle_or_unpowered_arm_asks_for_nothing() {
    let off = InfusionArm::place(&[]).unwrap().view();
    assert_eq!((off.recipe, off.demand_per_s()), (None, 0));
    let mut a = InfusionArm::place(&[]).unwrap();
    a.edit("next", &[]).unwrap();
    let v: ArmView = a.view();
    assert_eq!(v.demand_per_s(), 5);
    assert_eq!(v.chest_order(), None);
}

#[test]
fn takes_one_batch_then_places_each_item_and_starts() {
    let mut a = ready();
    let (inputs, out, batch) = a.view().chest_order().unwrap();
    assert_eq!(inputs, [("quartz".to_owned(), 1), ("glass".to_owned(), 2)]);
    assert_eq!((out.1, batch), (0, 0));
    a.edit("crafted", &["0"]).unwrap();
    assert!(a.edit("crafted", &["0"]).is_err(), "同一批不能答两次");
    assert_eq!((a.view().held, a.view().chest_order()), (3, None));

    let mut now = 0;
    let mut did = Vec::new();
    while a.view().chest_order().is_none() {
        assert_eq!(a.view().hand(), None, "还没到时候");
        a.advance(now, now + 499, 0);
        assert_eq!(a.view().hand(), None);
        a.advance(now + 499, now + 500, 0);
        now += 500;
        did.push(a.view().hand().unwrap());
        a.edit("done", &[]).unwrap();
    }
    assert_eq!(
        did,
        [
            Hand::Put("quartz".into()),
            Hand::Put("glass".into()),
            Hand::Put("glass".into()),
            Hand::Start("resonance_crystal".into()),
        ]
    );
}

#[test]
fn save_round_trip_and_dismantle_returns_held_items() {
    let mut a = ready();
    a.edit("crafted", &["0"]).unwrap();
    a.advance(0, 500, 0);
    a.edit("done", &[]).unwrap();
    a.advance(500, 700, 0);
    assert_eq!(InfusionArm::decode(&a.encode()).unwrap(), a);
    assert_eq!(a.dismantle(None).unwrap(), b"items:glass,glass");
    let bytes = a.encode();
    assert!(InfusionArm::decode(&bytes[..bytes.len() - 1]).is_err());
}
