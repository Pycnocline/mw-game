//! CLAIMS 实际命令记录的幂等、读档、线程与停用验证。
use mw_mod_claims::{ClaimsModule, ClaimsSnapshot, CLAIMS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize, enabled: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(ClaimsModule);
    if !enabled {
        set.disable(CLAIMS_ID);
    }
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(CLAIMS_ID).unwrap();
    let cmd = RawCmd {
        target: CLAIMS_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    };
    let before = w.digest();
    let Ok(receipt) = w.submit(cmd.clone()) else {
        assert_eq!(before, w.digest());
        return Err(text.into());
    };
    let after = w.digest();
    assert_eq!(w.submit(cmd).unwrap(), receipt);
    assert_eq!(after, w.digest());
    Ok(receipt.output)
}

fn snap(w: &World) -> &ClaimsSnapshot {
    w.snapshot::<ClaimsSnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = build(1, false);
    assert_eq!(off.load(&mut store).unwrap().kept_domains, vec![CLAIMS_ID]);
    assert!(off.snapshot::<ClaimsSnapshot>().is_none());
    off.save(&mut store).unwrap();
    off.step().unwrap();
    let mut next = build(threads, true);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}
use mw_claims::{Action, Verdict};
use mw_mod_claims::{legacy_home, sync_local_home, LOCAL_PLAYER};
use mw_world::{BlockPos, Coord};
#[test]
fn sync_local_home_imports_once_and_never_touches_spawn() {
    let mut store = MemoryStore::default();
    let mut w = build(1, true);
    let legacy = "home 10 20 -30\nwp 基地\t5 6 7\n";
    let imported = sync_local_home(&mut w, legacy, None).unwrap();
    assert_eq!(imported, Some(BlockPos::new(10, 20, -30)));
    assert_eq!(snap(&w).homes[&LOCAL_PLAYER].0, BlockPos::new(10, 20, -30));

    let rev_before = w.revision(CLAIMS_ID);
    let changed_legacy = "home 99 99 99\n";
    let kept = sync_local_home(&mut w, changed_legacy, None).unwrap();
    assert_eq!(kept, Some(BlockPos::new(10, 20, -30)));
    assert_eq!(w.revision(CLAIMS_ID), rev_before);

    let updated = sync_local_home(&mut w, changed_legacy, Some(BlockPos::new(1, 2, 3))).unwrap();
    assert_eq!(updated, Some(BlockPos::new(1, 2, 3)));
    w.save(&mut store).unwrap();

    let mut reopened = build(1, true);
    reopened.load(&mut store).unwrap();
    assert_eq!(
        sync_local_home(&mut reopened, "home -5 -6 -7\n", None).unwrap(),
        Some(BlockPos::new(1, 2, 3))
    );
    assert!(run(&mut reopened, LOCAL_PLAYER, "spawn 0 0 0").is_err());
}

#[test]
fn identity_controls_access_and_home_import_never_overwrites() {
    let play = |n, steps: &[u64]| {
        let mut w = build(n, true);
        let pos = BlockPos::new(-1, 20, 0);
        run(&mut w, 1, "team base").unwrap();
        run(&mut w, 1, "claim -1 0").unwrap();
        assert!(run(&mut w, 2, "unclaim -1 0").is_err());
        run(&mut w, 1, "invite 2 guest").unwrap();
        assert_eq!(
            snap(&w).permissions.check(2, pos, Action::OpenDoor),
            Verdict::Allow
        );
        assert_ne!(
            snap(&w).permissions.check(2, pos, Action::OpenChest),
            Verdict::Allow
        );
        assert!(run(&mut w, 2, "tier 2 member").is_err());
        run(&mut w, 1, "tier 2 member").unwrap();
        assert_eq!(
            snap(&w).permissions.check(2, pos, Action::OpenChest),
            Verdict::Allow
        );
        assert_eq!(legacy_home(None), None);
        run(
            &mut w,
            1,
            &String::from_utf8(legacy_home(Some(pos)).unwrap()).unwrap(),
        )
        .unwrap();
        assert!(run(&mut w, 1, "home_import 0 0 0").is_err());
        assert!(run(&mut w, 1, "spawn 0 0 0").is_err());
        w.advance(9).unwrap();
        run(&mut w, 1, "home").unwrap();
        w.advance(1200).unwrap();
        run(&mut w, 2, "home_set 7 8 9").unwrap();
        run(&mut w, 2, "home").unwrap();
        let mut w = reload(&w, n);
        run(&mut w, 2, "damage").unwrap();
        for dt in steps {
            w.advance(*dt).unwrap();
        }
        assert!(snap(&w).arrivals.is_empty());
        w.advance(1).unwrap();
        assert_eq!(snap(&w).arrivals[&1].destination, pos);
        assert_eq!(snap(&w).arrivals[&1].at_ms, 10_009);
        assert!(run(&mut w, 1, "home").is_err());
        w.advance(1200).unwrap();
        assert!(!snap(&w).arrivals.contains_key(&2));
        reload(&w, n).digest()
    };
    for n in [2, 4, 8] {
        assert_eq!(play(1, &[8799]), play(n, &[3000, 5700, 99]));
    }
}

#[test]
fn claims_host_roundtrips_and_controls_public_visibility() {
    use mw_mod_claims::{ClaimRect, ClaimsHost};
    let mut host = ClaimsHost::open(None).unwrap();
    host.apply(1, 0, "team north").unwrap();
    host.apply(1, 0, "claim 1 -2").unwrap();
    host.apply(1, 0, "invite 2 guest").unwrap();
    let expected = vec![ClaimRect {
        x: 16,
        z: -32,
        w: 16,
        h: 16,
        name: "north".into(),
    }];
    assert_eq!(host.visible_claims(1), expected);
    assert_eq!(host.visible_claims(2), expected);
    assert!(host.visible_claims(3).is_empty());
    assert!(!host.can_edit(2, BlockPos::new(16, 10, -32)));
    assert!(host.can_edit(1, BlockPos::new(16, 10, -32)));
    assert!(
        host.can_edit(3, BlockPos::new(0, 10, 0)),
        "unclaimed allows"
    );
    assert!(host.apply(2, 0, "public on").is_err(), "owner only");
    host.apply(1, 0, "public on").unwrap();
    assert_eq!(host.visible_claims(3), expected);
    let saved = host.save();
    let mut back = ClaimsHost::open(Some(&saved)).unwrap();
    assert_eq!(back.visible_claims(3), expected);
    back.apply(1, 0, "unclaim 1 -2").unwrap();
    assert!(back.visible_claims(1).is_empty());
    assert!(ClaimsHost::open(Some(b"bad")).is_err());
}

#[test]
fn homes_at_the_ends_of_the_coordinate_range_survive_a_reload() {
    let far = BlockPos::new(Coord::MAX, 64, Coord::MIN);
    let mut w = build(1, true);
    sync_local_home(&mut w, "", Some(far)).unwrap();
    let next = reload(&w, 2);
    assert_eq!(snap(&next).homes[&LOCAL_PLAYER].0, far);
}
