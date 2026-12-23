use mw_claims::*;
use mw_world::{coord, BlockPos, Coord};
const HERE: BlockPos = BlockPos::new(0, 0, 0);
const ACT: [Action; 8] = [
    Action::View,
    Action::OpenDoor,
    Action::UsePublicTerminal,
    Action::OpenChest,
    Action::UseMachine,
    Action::UseItem,
    Action::Place,
    Action::Break,
];
fn col(x: i32) -> Col {
    Col { x: coord(x), z: 0 }
}
fn denial(have: Tier, need: Tier) -> Verdict {
    Verdict::Deny(DenyReason::NeedTier { have, need })
}

#[test]
fn negative_columns_and_permissions() {
    assert_eq!(Col::of(BlockPos::new(15, 64, -1)), Col { x: 0, z: -1 });
    assert_eq!(Col::of(BlockPos::new(16, 0, 0)), col(1));
    assert_eq!(Col::of(BlockPos::new(-1, 5, -16)), Col { x: -1, z: -1 });
    assert_eq!(
        Col::of(BlockPos::new(5, -100, 5)),
        Col::of(BlockPos::new(5, 300, 5))
    );
    for (i, a) in ACT.into_iter().enumerate() {
        assert!(tier_allows(Tier::Member, a));
        assert_eq!(tier_allows(Tier::Guest, a), i <= 2);
        assert_eq!(tier_allows(Tier::Other, a), i == 0);
    }
}
#[test]
fn member_quota_and_shrink() {
    let mut r = Registry::new();
    let t = r.create_team(1, "group").unwrap();
    assert_eq!(r.claim_rect(1, col(15), col(0)), Ok(16));
    assert_eq!(
        r.claim(1, col(16)),
        Err(ClaimError::OverQuota { used: 16, cap: 16 })
    );
    r.invite(1, 2, Tier::Member).unwrap();
    assert_eq!(r.quota(t), (16, 32));
    r.claim(2, col(16)).unwrap();
    assert_eq!(r.claim_rect(2, col(15), col(19)), Ok(3));
    r.remove(2, 2).unwrap();
    assert_eq!(r.quota(t), (20, 16));
    assert_eq!(
        r.claim(1, col(20)),
        Err(ClaimError::OverQuota { used: 20, cap: 16 })
    );
    for x in 0..20 {
        assert_eq!(
            r.check(2, BlockPos::new(x * 16, 0, 0), Action::Break),
            denial(Tier::Other, Tier::Member)
        )
    }
    for x in 0..5 {
        r.unclaim(1, col(x)).unwrap()
    }
    assert_eq!(r.claim(1, col(20)), Ok(()));
}
#[test]
fn conflict_atomicity_and_boundaries() {
    let mut r = Registry::new();
    let t = r.create_team(1, "a").unwrap();
    let u = r.create_team(2, "b").unwrap();
    r.claim(1, col(0)).unwrap();
    let before = r.to_bytes();
    assert_eq!(r.claim(2, col(0)), Err(ClaimError::Taken { by: t }));
    assert_eq!(
        r.claim_rect(2, col(-1), col(1)),
        Err(ClaimError::Taken { by: t })
    );
    assert!(r
        .claim_rect(
            2,
            Col {
                x: Coord::MIN,
                z: Coord::MIN
            },
            Col {
                x: Coord::MAX,
                z: Coord::MAX
            }
        )
        .is_err());
    assert_eq!(r.to_bytes(), before);
    assert_eq!(r.quota(u), (0, 16));
    assert!(r.can_place_boundary(1, HERE));
    assert!(!r.can_place_boundary(2, HERE));
    assert!(r.can_place_boundary(2, BlockPos::new(16, 0, 0)));
    assert_eq!(r.claim_rect(2, col(1), col(2)), Ok(2));
}
#[test]
fn owner_guest_flags_and_disband() {
    let mut r = Registry::new();
    let t = r.create_team(1, "a").unwrap();
    r.invite(1, 2, Tier::Member).unwrap();
    r.claim(1, col(0)).unwrap();
    assert_eq!(r.check(2, HERE, Action::Break), Verdict::Allow);
    r.set_tier(1, 2, Tier::Guest).unwrap();
    assert_eq!(r.quota(t), (1, 16));
    assert_eq!(
        r.check(2, HERE, Action::Break),
        denial(Tier::Guest, Tier::Member)
    );
    assert_eq!(r.check(2, HERE, Action::OpenDoor), Verdict::Allow);
    assert_eq!(r.remove(1, 1), Err(TeamError::IsOwner));
    assert_eq!(r.invite(2, 4, Tier::Member), Err(TeamError::NotOwner));
    assert_eq!(r.invite(3, 4, Tier::Member), Err(TeamError::NotOwner));
    r.create_team(3, "b").unwrap();
    assert_eq!(r.invite(3, 2, Tier::Guest), Err(TeamError::AlreadyInTeam));
    assert_eq!(r.claim(2, col(1)), Err(ClaimError::NotOwner));
    assert!(!r.hostile_spawn_allowed(HERE));
    assert!(r.hostile_spawn_allowed(BlockPos::new(0, 0, -1)));
    assert_eq!(r.join(4, t), Err(TeamError::Closed));
    let mut f = Flags {
        use_item_min: Tier::Guest,
        ..Default::default()
    };
    r.set_flags(1, f).unwrap();
    assert_eq!(r.check(2, HERE, Action::UseItem), Verdict::Allow);
    assert_eq!(
        r.check(3, HERE, Action::UseItem),
        denial(Tier::Other, Tier::Guest)
    );
    f.use_item_min = Tier::Other;
    f.free_join = true;
    r.set_flags(1, f).unwrap();
    r.join(4, t).unwrap();
    assert_eq!(r.check(3, HERE, Action::UseItem), Verdict::Allow);
    r.remove(1, 2).unwrap();
    assert_eq!(
        r.check(2, HERE, Action::OpenDoor),
        denial(Tier::Other, Tier::Guest)
    );
    r.disband(1).unwrap();
    assert_eq!(r.team_of(4), None);
    assert_eq!(r.check(2, HERE, Action::Break), Verdict::Allow);
}
#[test]
fn seeded_atomic_round_trips() {
    let mut r = Registry::new();
    let mut seed = 37u64;
    let mut draw = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut last = BTreeMap::new();
    for index in 0..2000 {
        let a = draw() % 8;
        let b = draw() % 8;
        let x = (draw() % 30) as i32 - 15;
        let end = x + (draw() % 5) as i32;
        match draw() % 8 {
            0 => {
                let _ = r.create_team(a, "a");
            }
            1 => {
                let _ = r.invite(a, b, Tier::Member);
            }
            2 => {
                let _ = r.remove(a, b);
            }
            3 => {
                let _ = r.unclaim(a, col(x));
            }
            4 => {
                let _ = r.disband(a);
            }
            _ => {
                let before = r.to_bytes();
                if r.claim_rect(a, col(x), col(end)).is_err() {
                    assert_eq!(before, r.to_bytes())
                }
            }
        }
        let bytes = r.to_bytes();
        let restored = Registry::from_bytes(&bytes).unwrap();
        assert_eq!(restored.to_bytes(), bytes);
        for id in 0..8 {
            if let Some(t) = r.team_of(id) {
                let (used, cap) = r.quota(t);
                let old = last.insert(t, (used, cap));
                if used > cap {
                    let (old_used, old_cap) = old.unwrap();
                    assert!(old_cap > cap || old_used >= used);
                    assert!(r.claim(id, col(20)).is_err());
                }
                let count = (-15..20)
                    .filter(|x| r.owner_at(BlockPos::new(16 * x, 0, 0)) == Some(t))
                    .count();
                assert_eq!(used, count as u32);
            }
        }
        let pos = BlockPos::new(coord(x * 16), 50, 0);
        for act in ACT {
            assert_eq!(r.check(b, pos, act), restored.check(b, pos, act))
        }
        assert_eq!(
            r.hostile_spawn_allowed(pos),
            restored.hostile_spawn_allowed(pos)
        );
        assert!(Registry::from_bytes(&bytes[..index % bytes.len()]).is_err());
    }
}

#[test]
fn visible_claims_hide_other_teams_private_claims_and_default_old_saves_private() {
    let mut r = Registry::new();
    let t1 = r.create_team(1, "alpha").unwrap();
    r.invite(1, 2, Tier::Guest).unwrap();
    r.create_team(3, "beta").unwrap();
    r.claim(1, Col { x: -2, z: 3 }).unwrap();
    let want = vec![ClaimRect {
        x: -32,
        z: 48,
        w: 16,
        h: 16,
        name: "alpha".into(),
    }];
    assert_eq!(r.visible_claims(1), want);
    assert_eq!(r.visible_claims(2), want, "team guest sees own team claims");
    assert!(
        r.visible_claims(3).is_empty(),
        "other team must not see private claim"
    );
    assert!(
        r.visible_claims(99).is_empty(),
        "unaffiliated player must not see private claim"
    );
    let mut flags = r.flags(t1).unwrap();
    assert!(!flags.public);
    flags.public = true;
    r.set_flags(1, flags).unwrap();
    assert_eq!(r.visible_claims(3), want, "public claim is visible");
    r.unclaim(1, Col { x: -2, z: 3 }).unwrap();
    assert!(r.visible_claims(1).is_empty());
    assert!(r.visible_claims(3).is_empty());

    // Old serialized Flags without `public` field load as private (`false`).
    let old = r#"[1,1,[[1,{"owner":1,"name":"old","flags":{"no_hostile_spawn":true,"use_item_min":"Member","free_join":false}}]],[[1,[1,"Member"]]],[[{"x":0,"z":0},1]]]"#;
    let loaded = Registry::from_bytes(old.as_bytes()).unwrap();
    assert!(!loaded.flags(1).unwrap().public);
    assert!(loaded.visible_claims(2).is_empty());
    assert_eq!(loaded.visible_claims(1).len(), 1);
}
use std::collections::BTreeMap;
