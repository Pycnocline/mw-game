use mw_diet::*;
use std::collections::BTreeMap;

fn at(x: i32) -> Pos {
    Pos { x, y: 0, z: 0 }
}
fn bin(x: i32, dist: u32, n: u32) -> Cabinet {
    let mut c = Cabinet::new(at(x), dist);
    c.slots[0] = Some(("berry".into(), n));
    c
}
fn need(n: u32) -> Need {
    Need {
        items: vec![("berry".into(), n)],
        ..Need::default()
    }
}

#[test]
fn cabinet_distance_slots_and_player_are_stable() {
    let mut k = Kitchen {
        cabinets: vec![bin(2, 2, 2), bin(1, 1, 2)],
        ..Kitchen::default()
    };
    let mut p = BTreeMap::from([("berry".into(), 5)]);
    let a = plan(&k, &p, &need(3)).unwrap();
    let src = |x| Src::Cabinet {
        pos: at(x),
        slot: 0,
    };
    assert_eq!(
        a.takes,
        [(src(1), "berry".into(), 2), (src(2), "berry".into(), 1)]
    );
    apply(&mut k, &mut p, &a);
    assert_eq!(p["berry"], 5);
    k.cabinets[1] = bin(1, 1, 5);
    k.cabinets[1].reserved = true;
    let b = plan(&k, &p, &need(3)).unwrap();
    assert_eq!(
        b.takes,
        [
            (src(2), "berry".into(), 1),
            (Src::Player, "berry".into(), 2)
        ]
    );
    apply(&mut k, &mut p, &b);
    assert_eq!(p["berry"], 3);
    assert_eq!(k.cabinets[1].slots[0], Some(("berry".into(), 5)));
    let mut k = Kitchen {
        cabinets: vec![bin(1, 1, 1), bin(-1, 1, 1)],
        ..Kitchen::default()
    };
    k.cabinets[1].slots[1] = Some(("berry".into(), 2));
    let a = plan(&k, &p, &need(2)).unwrap();
    assert_eq!(a.takes[0].0, src(-1));
    assert_eq!(
        a.takes[1].0,
        Src::Cabinet {
            pos: at(-1),
            slot: 1
        }
    );
}

#[test]
fn shortages_and_stale_plans_never_partial_debit() {
    let mut k = Kitchen {
        cabinets: vec![bin(1, 1, 2)],
        processes: ["切".into(), "煮".into()].into(),
        water_micro: 0,
    };
    let mut p = BTreeMap::from([("meat".into(), 1)]);
    let n = Need {
        items: vec![("berry".into(), 2), ("meat".into(), 1)],
        processes: vec!["切".into(), "煮".into()],
        water_micro: 30,
    };
    let before = k.clone();
    let result = plan(&k, &p, &n);
    assert_eq!(classify(&result), Group::OneShort);
    assert_eq!(result, Err(vec![Short::Water { missing_micro: 30 }]));
    assert_eq!(before, k);
    k.water_micro = 30;
    let chosen = plan(&k, &p, &n).unwrap();
    p.clear();
    let saved = k.clone();
    assert!(!try_apply(&mut k, &mut p, &chosen));
    assert_eq!(k, saved);
    k.processes.clear();
    let result = plan(&k, &p, &n);
    assert_eq!(classify(&result), Group::Cannot);
    assert_eq!(result.unwrap_err().len(), 3);
}

#[test]
fn first_request_wins_without_overdrawing_stock() {
    for first in [0, 1] {
        let mut k = Kitchen {
            cabinets: vec![bin(1, 1, 4)],
            ..Kitchen::default()
        };
        let mut players = [BTreeMap::new(), BTreeMap::new()];
        let r = run_in_order(
            &mut k,
            &mut players,
            &[(first, need(3)), (1 - first, need(3))],
        );
        assert_eq!(classify(&r[0]), Group::Can);
        assert_eq!(
            r[1],
            Err(vec![Short::Item {
                id: "berry".into(),
                missing: 2
            }])
        );
        assert_eq!(k.cabinets[0].slots[0], Some(("berry".into(), 1)));
    }
}

#[test]
fn face_connections_cap_and_refresh_on_edits() {
    let parts: Vec<_> = (1..=33).map(at).collect();
    let mut cache = LayoutCache::new(at(0), &parts);
    assert_eq!(cache.get().excluded, 1);
    assert_eq!(
        cache.get().members,
        (1..=32).map(|i| (at(i), i as u32)).collect::<Vec<_>>()
    );
    cache.set(at(2), false);
    assert_eq!(cache.get().members, [(at(1), 1)]);
    cache.set(at(2), true);
    cache.set(at(-1), true);
    assert_eq!(cache.get().members[0], (at(-1), 1));
    assert_eq!(cache.get().excluded, 2);
    assert!(layout(at(i32::MAX), &[at(i32::MIN)]).members.is_empty());
    assert!(layout(at(0), &[Pos { x: 1, y: 1, z: 0 }])
        .members
        .is_empty());
}

#[test]
fn kitchen_bytes_and_duplicate_input_conservation() {
    let mut k = Kitchen {
        water_micro: 900,
        cabinets: vec![bin(-2, 1, 64), bin(2, 3, 40)],
        ..Kitchen::default()
    };
    let mut bag = BTreeMap::from([("berry".into(), 30)]);
    let mut left = 134;
    for n in 1..=24 {
        let mut req = need(n);
        req.items.push(("berry".into(), 1));
        req.water_micro = 30;
        let bytes = k.encode();
        k = Kitchen::decode(&bytes).unwrap();
        assert_eq!(k.encode(), bytes);
        if let Ok(chosen) = plan(&k, &bag, &req) {
            assert!(try_apply(&mut k, &mut bag, &chosen));
            left -= n + 1;
        } else {
            assert!(left < n + 1);
        }
        let cabinets = k
            .cabinets
            .iter()
            .flat_map(|c| c.slots.iter().flatten())
            .map(|v| v.1)
            .sum::<u32>();
        assert_eq!(cabinets + bag.get("berry").copied().unwrap_or(0), left);
    }
    let bytes = k.encode();
    for i in 0..bytes.len() {
        assert!(Kitchen::decode(&bytes[..i]).is_err());
    }
    assert!(Variety::decode(&[1, 13]).is_err());
    assert!(Hunger::decode(&[0; 6]).is_err());
}
