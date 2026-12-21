//! 可独立复算的厨房、衰减和已迁移桌面饮食状态回归。
use mw_diet::{Category, DietRules, Hunger, Intensity};
use mw_mod_diet::{DietModule, DietSnapshot, DietSystem, PlayerDiet, DIET_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, System, World, WorldConfig};

fn world(threads: usize, tick_ms: u32) -> World {
    ModuleSet::new()
        .add(DietModule)
        .build(WorldConfig {
            threads,
            tick_ms,
            seed: 9,
        })
        .unwrap()
}
fn cmd(w: &World, op: u64, payload: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        expected_revision: w.snapshot::<DietSnapshot>().unwrap().0,
        target: DIET_ID.into(),
        payload: payload.as_bytes().to_vec(),
    }
}
#[test]
fn menu_kitchen_and_segmented_decay() {
    let mut baseline = None;
    for (threads, tick_ms) in [(1, 50), (2, 10), (4, 1000), (8, 25)] {
        let mut w = world(threads, tick_ms);
        assert_eq!(w.registry().names("item").unwrap().names().len(), 155);
        w.submit(cmd(&w, 1, "player_join 1")).unwrap();
        let add = cmd(&w, 2, "bag_put 1 base:produce_berry 2");
        let r = w.submit(add.clone()).unwrap();
        assert_eq!(r, w.submit(add).unwrap());
        assert!(w
            .submit(cmd(&w, 2, "bag_put 1 base:produce_berry 4"))
            .is_err());

        let digest = w.digest();
        assert!(w
            .submit(cmd(&w, 3, "prepare 1 base:dish_drink_berry"))
            .is_err());
        assert_eq!(digest, w.digest());
        w.submit(cmd(&w, 4, "kitchen_process 榨")).unwrap();
        w.submit(cmd(&w, 5, "prepare 1 base:dish_drink_berry"))
            .unwrap();
        assert!(w
            .submit(cmd(&w, 6, "prepare 1 base:dish_drink_berry"))
            .is_err());
        assert!(w
            .submit(cmd(&w, 7, "consume 1 base:dish_drink_berry"))
            .is_err());
        if threads == 1 {
            w.advance(480000).unwrap();
        } else {
            for dt in [1, 119998, 2, 234, 359765] {
                w.advance(dt).unwrap();
            }
        }
        let s = w.snapshot::<DietSnapshot>().unwrap().1;
        assert_eq!(s.players[0].hunger_bar, 18);
        assert!(s.players[0].bag.len() == 1);
        let eat = cmd(&w, 8, "consume 1 base:dish_drink_berry");
        let r = w.submit(eat.clone()).unwrap();
        assert_eq!(r, w.submit(eat).unwrap());
        let s = w.snapshot::<DietSnapshot>().unwrap().1;
        assert_eq!(
            (
                s.players[0].hunger_bar,
                s.players[0].nutrients,
                s.players[0].variety_distinct
            ),
            (20, [0, 20, 0, 0], 1)
        );
        assert!(s.players[0].bag.is_empty());
        assert_eq!(*baseline.get_or_insert(w.digest()), w.digest());
    }
}
#[test]
fn save_keeps_served_food_and_phase() {
    let mut w = world(1, 50);
    w.submit(cmd(&w, 1, "player_join 1")).unwrap();
    w.submit(cmd(&w, 2, "kitchen_process 煎")).unwrap();
    w.submit(cmd(&w, 3, "bag_put 1 base:egg 3")).unwrap();
    w.submit(cmd(&w, 4, "prepare 1 base:dish_fry_egg")).unwrap();
    w.advance(239999).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = ModuleSet::new()
        .add(DietModule)
        .disable(DIET_ID)
        .build(WorldConfig::default())
        .unwrap();
    off.load(&mut store).unwrap();
    off.save(&mut store).unwrap();
    assert!(off.snapshot::<DietSnapshot>().is_none());
    off.advance(4000).unwrap();
    let mut b = world(2, 50);
    b.load(&mut store).unwrap();
    assert_eq!(w.digest(), b.digest());
    for x in [&mut w, &mut b] {
        x.advance(1).unwrap();
        x.submit(cmd(x, 5, "consume 1 base:dish_fry_egg")).unwrap();
        x.advance(120000).unwrap();
        assert_eq!(
            x.snapshot::<DietSnapshot>().unwrap().1.players[0].nutrients,
            [0, 0, 19, 0]
        );
    }
    assert_eq!(w.digest(), b.digest());
    let s = DietSystem::empty();
    assert!(s.restore(2, &s.save()).is_err());
    assert!(s.restore(1, &[1, 2]).is_err());
}
#[test]
fn desktop_bar_replay_and_extended_text() {
    let mut p = PlayerDiet::from_text("strict 7").unwrap();
    assert_eq!(p.text(), "strict 7");
    let preset = Intensity::Strict.preset();
    let mut old = Hunger::new(&preset);
    old.bar = 7;
    for dt in [255, 120000, 10607, 20000] {
        old.tick(&preset, dt);
        p.advance(dt);
        assert_eq!(old.bar, p.bar());
    }
    for key in ["berry", "apple", "carrot", "pear"] {
        assert!(p.eat(key, 3, &[Category::Produce]));
        old.eat(&preset, 2);
        assert_eq!(old.bar, p.bar());
    }
    assert_eq!(
        p.nutrition(&DietRules {
            nutrients: true,
            variety: true
        })
        .buffs
        .regen,
        20
    );
    let text = p.text();
    assert_eq!(PlayerDiet::from_text(&text).unwrap(), p);
    assert!(PlayerDiet::from_text(&format!("{text}00")).is_none());
}
