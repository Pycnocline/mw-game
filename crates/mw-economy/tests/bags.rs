use mw_economy::*;

fn issuer() -> Issuer {
    Issuer::from_json(
        42,
        BAGS_JSON,
        &|k| {
            matches!(
                k,
                "torch" | "coal" | "pouch" | "charcoal" | "strap" | "leather_pack"
            )
        },
        &|_| false,
    )
    .unwrap()
}
#[test]
fn pity_tracks_issues_by_player_and_tier() {
    let mut i = issuer();
    let mut first = Vec::new();
    for event in (0..9).rev() {
        if event == 4 {
            i.issue_with(100, 1, 2, 0, 0).unwrap();
            i.issue_with(101, 7, 1, 0, 0).unwrap();
        }
        let b = i.issue_with(event, 1, 1, 0, 0).unwrap();
        assert!(!b.rare);
        first.push(b.id);
    }
    assert_eq!(i.progress(1, 1), (1, 9));
    let mut saved = Issuer::decode(&i.encode()).unwrap();
    for state in [&mut i, &mut saved] {
        let tenth = state.issue_with(9, 1, 1, 0, 0).unwrap();
        assert!(tenth.rare);
        assert_eq!(state.progress(1, 1), (10, 10));
        assert_eq!(state.issue(9, 1, 1), Ok(tenth.clone()));
        assert_eq!(state.open(tenth.id, true).unwrap().items, tenth.items);
        for &id in first.iter().rev() {
            state.open(id, true).unwrap();
        }
        assert_eq!(state.progress(1, 1), (10, 10));
        assert!(!state.issue_with(10, 1, 1, 0, 0).unwrap().rare);
        assert_eq!(state.progress(1, 1), (9, 11));
        assert_eq!(state.progress(1, 2), (9, 1));
        assert_eq!(state.progress(7, 1), (9, 1));
    }
    assert_eq!(i, saved);
}
#[test]
fn group_and_item_boundaries() {
    let mut t: Vec<BagTable> = serde_json::from_str(BAGS_JSON).unwrap();
    t[0].groups[0].push(BagItem {
        key: "second".into(),
        count: 2,
        weight: 3,
    });
    let mut i = Issuer::new(0, t).unwrap();
    for (event, (g, r, k)) in [
        (6999, 2499, "torch"),
        (0, 2500, "second"),
        (7000, 0, "coal"),
        (9499, 9999, "coal"),
        (9500, 0, "pouch"),
        (9999, 9999, "pouch"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = i.issue_with(event as u64, 1, 1, g, r).unwrap();
        assert_eq!(b.items[0].0, k);
        assert_eq!(b.rare, k == "pouch");
    }
    assert_eq!(
        i.issue_with(99, 1, 1, 10000, 0),
        Err(IssueError::InvalidRoll)
    );
}
#[test]
fn open_and_issue_retries() {
    let mut i = issuer();
    let b = i.issue(4, 1, 1).unwrap();
    let before = i.clone();
    assert_eq!(i.open(b.id, false), Err(OpenError::NoSpace));
    assert_eq!(i, before);
    assert_eq!(i.issue_with(4, 1, 1, 9500, 9999), Ok(b.clone()));
    let (r, fresh) = i.open_once(b.id, true).unwrap();
    assert!(fresh);
    assert_eq!(r.items, b.items);
    let mut saved = Issuer::decode(&i.encode()).unwrap();
    assert_eq!(saved.open(b.id, false), Ok(r.clone()));
    assert_eq!(saved.open_once(b.id, true), Ok((r, false)));
    assert_eq!(saved, i);
    assert_eq!(i.progress(1, 1), before.progress(1, 1));
}
#[test]
fn seeded_replay_and_histogram() {
    assert_eq!(judge(0, &[0]), 7535);
    assert_eq!(judge(0, &[1]), 5700);
    assert_eq!(judge(42, &[1, 2, 3]), 3602);
    let mut bins = [0; 4];
    for key in 0..4000 {
        bins[(judge(42, &[key]) / 2500) as usize] += 1;
    }
    assert!(bins.into_iter().all(|n| (900..=1100).contains(&n)));
    let mut t: Vec<BagTable> = serde_json::from_str(BAGS_JSON).unwrap();
    t[0].groups[1].push(BagItem {
        key: "second".into(),
        count: 2,
        weight: 1,
    });
    let mut i = Issuer::new(42, t).unwrap();
    i.issue(87, 1, 1).unwrap();
    i.issue(16, 1, 1).unwrap();
    let mut saved = Issuer::decode(&i.encode()).unwrap();
    assert_eq!(judge(42, &[1, 1, 2, 1]), 7127);
    assert_eq!(judge(42, &[1, 1, 2, 2]), 7246);
    let b = i.issue(42, 1, 1).unwrap();
    assert_eq!(b.id.seq, 2);
    assert_eq!(b.items, [("second".into(), 2)]);
    assert_eq!(saved.issue(42, 1, 1), Ok(b));
    assert_eq!(i.encode(), saved.encode());
}
#[test]
fn table_and_save_validation() {
    let mut t: Vec<BagTable> = serde_json::from_str(BAGS_JSON).unwrap();
    t[0].groups[0][0].key = "base:nope".into();
    let errors = validate_table(&t[0], &|k| k != "base:nope", &|k| k == "coal");
    assert_eq!(errors.len(), 2);
    assert!(errors[0].0.contains('1') && errors[0].0.contains("base:nope"));
    assert!(errors[1].0.contains("coal"));
    assert!(Issuer::from_json(0, BAGS_JSON, &|_| true, &|k| k == "coal").is_err());
    assert!(Issuer::new(1, vec![t[0].clone(), t[0].clone()]).is_err());
    t[0].groups[1].clear();
    assert!(Issuer::new(1, t).is_err());
    let mut i = issuer();
    i.issue(0, 1, 1).unwrap();
    let bytes = i.encode();
    assert!(Issuer::decode(&bytes[..bytes.len() - 1]).is_err());
    let bad = String::from_utf8(bytes)
        .unwrap()
        .replace("\"seq\":0", "\"seq\":1");
    assert!(Issuer::decode(bad.as_bytes()).is_err());
}
