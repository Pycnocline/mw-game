//! 生质反应釜与祭坛核心：废料转生质、邻格供给、灌注暂停与续灌、符文加成、存档。

use mw_mod_magic::{LifeCore, LifeReactor};
use mw_runtime::sites::supply_link::{Needs, Supplies};
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::Site;

fn run<S: Site>(site: &mut S, ms: u64) {
    let mut now = 0;
    while now < ms {
        let step = site.delay_ms(now).map_or(ms, |d| d.get()).min(ms - now);
        site.advance(now, now + step, 0);
        now += step;
    }
}

#[test]
fn reactor_turns_waste_into_twenty_ml_each() {
    let mut r = LifeReactor::place(&[]).unwrap();
    assert!(r.edit("store", &["stone", "1"]).is_err());
    r.edit("store", &["organic_waste", "3"]).unwrap();
    run(&mut r, 10_000);
    assert_eq!(r.view().supply("life_essence"), 60);
    assert_eq!(r.view().waste, 0);
    let got = r.edit("drain", &["life_essence", "50"]).unwrap();
    assert_eq!(got, b"life_essence=50");
    assert_eq!(LifeReactor::decode(&r.encode()).unwrap(), r);
}

#[test]
fn infusion_waits_for_essence_and_keeps_progress() {
    let mut c = LifeCore::place(&["1"]).unwrap();
    assert_eq!(c.view().need(), Some(("life_essence".into(), 10_000)));
    c.edit("store", &["stone", "2"]).unwrap();
    assert!(c.edit("infuse", &["life_altar_rune_speed"]).is_err());
    c.edit("infuse", &["rune_blank"]).unwrap();
    c.edit("fill", &["life_essence", "300"]).unwrap();
    run(&mut c, 60_000);
    assert_eq!(c.view().job, Some(("rune_blank", 300, 500)));
    assert!(c.view().stock().is_empty());
    let mut c = LifeCore::decode(&c.encode()).unwrap();
    c.edit("fill", &["life_essence", "300"]).unwrap();
    run(&mut c, 10_000);
    assert_eq!(c.view().stock(), vec![("rune_blank".to_owned(), 1)]);
    assert_eq!(c.view().ml, 100);
}

#[test]
fn tier_two_counts_runes_around_it() {
    let mut c = LifeCore::place(&["2"]).unwrap();
    c.advance(0, 1, 0);
    let WorldRequest::Read { id, .. } = &c.view().world_requests()[0] else {
        panic!("应当先读周围方块");
    };
    let id = id.to_string();
    let cap = "base:life_altar_rune_capacity";
    let speed = "base:life_altar_rune_speed";
    let air = "base:air";
    let args = [&id, cap, cap, cap, air, speed, air, air, air];
    c.edit("world", &args).unwrap();
    let v = c.view();
    assert_eq!((v.cap_ml, v.speed), (16_000, 25));
    assert_eq!(LifeCore::decode(&c.encode()).unwrap(), c);
}
