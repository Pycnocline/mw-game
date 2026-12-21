//! 私人配对、最后一格电、手持许可和库存边界。
use super::*;

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"ore","name":"矿","category":"material","max_stack":64}]}"#,
    )
    .unwrap()
}

fn visit(line: &str, charge: u8) -> Visit<'_> {
    Visit {
        player: 7,
        pos: HAND,
        line,
        charge,
        now: 123,
    }
}

#[test]
fn last_charge_opens_once_and_only_for_this_hand_before_expiry() {
    let items = items();
    let mut f = Frequencies::new(&Registry::new());
    let open = visit("freq:open:42", 1);
    assert_eq!(f.check(open, &items), None);
    f.pair([1, 2, 3], (7, 42));
    assert_eq!(f.check(Visit { player: 8, ..open }, &items), None);
    assert_eq!(f.check(open, &items), Some(0));
    f.apply(open, &items).unwrap();
    assert_eq!(f.check(visit("freq:open:42", 0), &items), None);
    let put = visit("freq:put:42:ore:1", 0);
    assert_eq!(f.check(put, &items), Some(0));
    for v in [
        Visit { charge: 1, ..put },
        Visit { player: 8, ..put },
        Visit {
            now: 120_123,
            ..put
        },
        visit("freq:put:41:ore:1", 0),
    ] {
        assert_eq!(f.check(v, &items), None);
    }
    f.apply(visit("freq:tune:41", 0), &items).unwrap();
    assert_eq!(f.check(put, &items), None);
}

#[test]
fn reassigning_or_removing_endpoints_preserves_the_eighteen_slot_account() {
    let items = items();
    let mut f = Frequencies::new(&Registry::new());
    let a = [1, 2, 3];
    let b = [4, 5, 6];
    f.pair(a, (7, 42));
    f.pair(b, (7, 42));
    let foreign = Visit {
        pos: a,
        player: 8,
        ..visit("freq:pair:42", 0)
    };
    assert_eq!(f.check(foreign, &items), None);
    f.apply(visit("freq:open:42", 1), &items).unwrap();
    let put = visit("freq:put:42:ore:1152", 0);
    assert_eq!(f.check(put, &items), Some(0));
    f.apply(put, &items).unwrap();
    assert_eq!(f.check(visit("freq:put:42:ore:1", 0), &items), None);
    let take = visit("freq:take:42:ore:1152", 0);
    f.pair(a, (7, 41));
    assert_eq!(f.check(take, &items), Some(0));
    assert_eq!(f.check(Visit { pos: a, ..take }, &items), None);
    f.remove(b);
    assert_eq!(f.check(take, &items), None);
    f.pair(a, (7, 42));
    assert_eq!(f.check(take, &items), None);
    assert_eq!(f.check(Visit { pos: a, ..take }, &items), Some(0));
}

#[test]
fn damaged_data_cannot_restore_a_full_charge_or_expose_private_stock() {
    for bytes in [
        &[1, 0, 0, 1][..],
        &[1, 1, 0, 17],
        &[1, 1, 0],
        &[2, 1, 0, 16],
    ] {
        assert!(Hand::read(Some(bytes)).is_none());
    }
    let mut w = FrequencyWindow {
        code: 42,
        paired: false,
        charge: Some(0),
        stock: Some(vec![("ore".into(), 1)]),
    };
    assert!(FrequencyWindow::decode(&w.encode()).is_err());
    w.paired = true;
    let bytes = w.encode();
    assert_eq!(FrequencyWindow::decode(&bytes).unwrap(), w);
    assert!(FrequencyWindow::decode(&bytes[..bytes.len() - 1]).is_err());
}
