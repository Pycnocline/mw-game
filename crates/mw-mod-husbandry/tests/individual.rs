//! 后代取出成个体物品、放回另一座蜂箱再繁殖。
//! 期望由规则独立推导：原野蜂寿命 12 周期（240 秒），繁殖力档给 2 只雄蜂，另有 1 只母蜂后代。
use mw_items::{Catalog, ItemRegistry, ItemStack};
use mw_mod_husbandry::{bee_from_item, bee_item, ApiarySite};
use mw_runtime::sites::Site;

fn items() -> ItemRegistry {
    let mut c = Catalog::default();
    c.append(
        r#"{"items":[{"key":"bee_queen","name":"q","category":"material"},
                     {"key":"bee_drone","name":"d","category":"material"}]}"#,
        r#"{"recipes":[]}"#,
    )
    .unwrap();
    c.build().unwrap().0
}

/// 放一只原野蜂王，推进到寿终。
fn lived(kind: &str) -> ApiarySite {
    let mut s = ApiarySite::place(&[kind]).unwrap();
    if kind == "industrial" {
        s.edit("apiary", &["power", "8"]).unwrap();
        s.edit("apiary", &["queen", "field", "field"]).unwrap();
    } else {
        s.edit("queen", &["field", "field"]).unwrap();
    }
    s.advance(0, 240_000, 7);
    s
}

fn offspring(s: &ApiarySite, kind: &str) -> usize {
    let v = s.view();
    if kind == "industrial" {
        v.apiary.offspring
    } else {
        v.offspring.len()
    }
}

#[test]
fn offspring_leave_as_items_and_come_back_to_breed() {
    let reg = items();
    for kind in ["wood", "industrial"] {
        let mut from = lived(kind);
        assert_eq!(offspring(&from, kind), 3, "{kind}");
        let free = from.view().free;
        let queen = from.edit("bees", &["take", "queen"]).unwrap();
        let drone = from.edit("bees", &["take", "drone"]).unwrap();
        assert_eq!(offspring(&from, kind), 1, "{kind}");
        assert_eq!(from.view().free, free + 2, "{kind}");
        assert!(from.edit("bees", &["take", "queen"]).is_err());

        let stacks: Vec<ItemStack> = [(true, queen), (false, drone)]
            .iter()
            .map(|(f, b)| bee_item(&reg, *f, b).unwrap())
            .collect();
        let mut to = ApiarySite::place(&[kind]).unwrap();
        let free = to.view().free;
        for stack in stacks {
            let (female, hex) = bee_from_item(&reg, stack).unwrap();
            let which = if female { "queen" } else { "drone" };
            to.edit("bees", &["put", which, &hex]).unwrap();
        }
        assert_eq!(to.view().free, free - 2, "{kind}");
        if kind == "industrial" {
            to.edit("apiary", &["breed"]).unwrap();
            assert_eq!(to.view().apiary.life, 12);
        } else {
            to.edit("breed", &[]).unwrap();
            assert_eq!(to.view().life, 12);
        }
        assert_eq!(offspring(&to, kind), 0, "{kind}");
        assert_eq!(to.view().free, free, "{kind}");
    }
}

#[test]
fn a_bad_genome_or_a_full_box_is_refused_without_side_effects() {
    let mut s = lived("wood");
    let before = s.encode();
    assert!(s.edit("bees", &["put", "queen", "zz"]).is_err());
    assert!(s.edit("bees", &["put", "queen", "00"]).is_err());
    assert!(s.edit("bees", &["put", "worker", "00"]).is_err());
    assert_eq!(s.encode(), before);
    let reg = items();
    let bare = ItemStack::new(reg.id("bee_queen").unwrap(), 1);
    assert!(bee_from_item(&reg, bare).is_err(), "空载体不能放进蜂箱");
}
