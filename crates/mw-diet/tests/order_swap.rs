//! 同样的需求换个先后，只改变谁拿到结果：各位次的结果和厨房余量都不变。
use mw_diet::*;
use std::collections::BTreeMap;

#[test]
fn swapping_any_two_commands_only_changes_who_is_served() {
    for stock in 0..=16u32 {
        for want in 1..=5u32 {
            let need = Need {
                items: vec![("berry".into(), want)],
                ..Need::default()
            };
            let run = |order: &[usize]| {
                let mut c = Cabinet::new(Pos { x: 1, y: 0, z: 0 }, 1);
                c.slots[0] = (stock > 0).then(|| ("berry".into(), stock));
                let mut k = Kitchen {
                    cabinets: vec![c],
                    ..Kitchen::default()
                };
                let mut players = vec![BTreeMap::new(); 4];
                let cmds: Vec<_> = order.iter().map(|&who| (who, need.clone())).collect();
                (run_in_order(&mut k, &mut players, &cmds), k)
            };
            let base = run(&[0, 1, 2, 3]);
            for a in 0..4 {
                for b in a + 1..4 {
                    let mut order = [0, 1, 2, 3];
                    order.swap(a, b);
                    assert_eq!(
                        run(&order),
                        base,
                        "库存 {stock}，每人 {want}，换 {a} 和 {b}"
                    );
                }
            }
        }
    }
}
