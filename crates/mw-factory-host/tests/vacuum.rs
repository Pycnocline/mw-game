//! 与逐箱、逐拍穷举核对空间索引、时钟与独立存档域。
use mw_factory_host::{is_vacuum_card, vacuum_samples, VacuumSite, SNAPSHOT_CARD, VACUUM_BLOCK};
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

#[test]
fn staggered_pulses_keep_order_across_reload_and_different_step_sizes() {
    fn schedule(reverse: bool) -> VacuumSite {
        let mut site = VacuumSite::default();
        let mut cells = vec![([1, 2, 3], 245), ([-1, 0, 1], 245), ([1, 3, 4], 10)];
        if reverse {
            cells.reverse();
        }
        for (p, t) in cells {
            assert!(site.place(p, t));
        }
        assert!(site.set_allow([1, 2, 3], Some(vec!["coal".into()])));
        assert!(site.set_allow([1, 3, 4], Some(vec![])));
        site
    }
    let drops = [(7, [0.; 3]), (2, [0.; 3])];
    let mut whole = schedule(false);
    let mut split = schedule(true);
    assert_eq!(whole.save(), split.save());
    let all = whole.candidates(1745, drops);
    let mut got = Vec::new();
    for t in [0, 509, 510, 511, 744, 745, 745, 1100, 1199, 1500, 1745] {
        got.extend(split.candidates(t, drops.into_iter().rev()));
        let bytes = split.save();
        split = VacuumSite::default();
        split.load(&bytes).unwrap();
    }
    assert_eq!(all, got);
    assert_eq!(all.len(), 18);
    assert_eq!(all[0].now_ms, 510);
    assert_eq!(all[0].allow.as_deref(), Some([].as_slice()));
    assert_eq!(all[2].chest, [-1, 0, 1]);
    assert_eq!(all[2].drop_id, 2);
    assert_eq!(all[2].allow, None);
    assert_eq!(all[4].allow.as_deref().unwrap(), ["coal"]);
    assert_eq!(split.next_due_ms(), Some(2010));
    assert_eq!(whole.save(), split.save());
}

#[test]
fn sparse_and_dense_chunk_queries_match_exhaustive_including_negative_floors() {
    for count in [1, 64, 65, 1100] {
        let mut site = VacuumSite::default();
        let cells: Vec<_> = (0..count)
            .map(|i| [i % 33 * 2 - 16, i / 33 - 16, (i % 8) * 16 - 16])
            .collect();
        for &pos in &cells {
            assert!(site.place(pos, 7));
        }
        let mut drops = vec![
            (5, [-22., -22., -22.]),
            (4, [-9.001, -9.001, -9.001]),
            (3, [-22.001, -16., -16.]),
            (2, [-9., -16., -16.]),
        ];
        for i in 0..256 {
            drops.push((
                10 + i,
                [
                    ((i * 17) % 83) as f32 - 27.1,
                    (i % 27) as f32 - 10.,
                    (i % 65) as f32 - 12.7,
                ],
            ));
        }
        let mut expected = Vec::new();
        for c in cells {
            for &(id, pos) in &drops {
                if (0..3).all(|k| (pos[k].floor() as i32 - c[k]).abs() <= 6) {
                    expected.push((c, id));
                }
            }
        }
        expected.sort_unstable();
        let got: Vec<_> = site
            .candidates(507, drops)
            .iter()
            .map(|v| (v.chest, v.drop_id))
            .collect();
        assert_eq!(got, expected);
    }
}

#[test]
fn empty_windows_do_not_poll_or_repeat_at_clock_limit() {
    let mut site = VacuumSite::default();
    for i in 0..500 {
        site.place([i, 1, 0], i as u64);
    }
    let never = std::iter::from_fn(|| panic!("未到拍期却遍历掉落"));
    assert!(site.candidates(499, never).is_empty());
    site.skip_to(u64::MAX - 1);
    assert_eq!(site.next_due_ms(), Some(u64::MAX));
    let pos = [(u64::MAX % 500) as i32, 1, 0];
    let drop = [(2, pos.map(|x| x as f32))];
    let last = site.candidates(u64::MAX, drop);
    assert_eq!(last.len(), 1);
    assert_eq!(last[0].chest, pos);
    assert_eq!(site.next_due_ms(), None);
    assert!(site.candidates(u64::MAX, drop).is_empty());
}

#[test]
fn registration_unload_replace_and_rebuild_never_expose_a_pipe_endpoint() {
    let mut reg = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    let id = reg.lookup(VACUUM_BLOCK).unwrap();
    assert!(reg.is_usable(id));
    let mut site = VacuumSite::new(&reg);
    let mut boxes = Containers::new(&reg, 64);
    let mut world = World::new();
    let pos = BlockPos::new(-16, 10, 15);
    let cell = [pos.x, pos.y, pos.z];
    world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
    world.set_block(pos, id);
    let events = world.drain_events();
    site.on_events(&world, &events, 234);
    assert_eq!(site.next_due_ms(), Some(734));
    assert!(boxes.is_chest(&world, pos));
    assert!(boxes.chest_at(&world, pos).is_some());
    assert!(!boxes.is_chest_block(&world, pos));
    assert!(boxes.chest_endpoint(&world, pos).is_none());
    assert!(site.toggle_card(cell, ["coal".into()]));
    let chunk = world.remove_chunk(pos.chunk()).unwrap();
    let events = world.drain_events();
    site.on_events(&world, &events, 458);
    world.insert_chunk(pos.chunk(), chunk);
    let events = world.drain_events();
    site.on_events(&world, &events, 678);
    assert_eq!(site.next_due_ms(), Some(734));
    assert_eq!(site.allow(cell).unwrap(), ["coal"]);
    world.set_block(pos, AIR);
    world.set_block(pos, id);
    let events = world.drain_events();
    site.on_events(&world, &events, 701);
    assert_eq!(site.next_due_ms(), Some(1201));
    assert_eq!(site.allow(cell), None);
    world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
    let events = world.drain_events();
    site.on_events(&world, &events, 710);
    assert!(!site.contains(cell));
    assert_eq!(site.next_due_ms(), None);
}

#[test]
fn invalid_state_is_atomic_and_cards_have_distinct_limits() {
    let (items, _) = mw_content::default_items().unwrap();
    let mut site = VacuumSite::default();
    site.place([0; 3], 100);
    for (card, n) in [
        ("filter_card", 9),
        (SNAPSHOT_CARD, 27),
        ("filter_card_wide", 36),
    ] {
        assert!(items.id(card).is_some());
        assert!(is_vacuum_card(card));
        let sample = vacuum_samples(
            card,
            (0..40).rev().flat_map(|i| [i.to_string(), i.to_string()]),
        );
        assert_eq!(sample.len(), n);
        assert!(sample.contains(&"39".to_string()));
        assert!(site.set_allow([0; 3], Some(sample)));
    }
    assert!(items.id("chest_vacuum").is_some());
    let state = site.save();
    let duplicate = [&state[..], &state[9..]].concat();
    for bad in [
        &state[..8],
        &state[..state.len() - 1],
        &duplicate[..],
        &[2u8][..],
    ] {
        assert!(site.load(bad).is_err());
        assert_eq!(site.save(), state);
    }
}
