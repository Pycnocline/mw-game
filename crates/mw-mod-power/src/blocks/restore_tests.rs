//! 对照逐条接线和批量恢复，覆盖跨区块、遮挡、电量核对及安装次序。
use super::*;
use mw_world::from_i64;

#[test]
fn batch_restore_matches_individual_edits_through_rewiring_and_sunlight() {
    let mut direct = Blocks::new().unwrap();
    for text in [
        "place 16 0 0 base:solar_panel_t1",
        "place 15 0 0 base:cable",
        "place 15 0 1 base:battery",
        "place 14 0 0 base:cable",
        "place 14 0 1 base:battery",
        "place 13 0 0 base:generator",
        "fuel 13 0 0 base:coal 2",
        "place 16 1 0 base:cable",
    ] {
        direct.command(0, text.as_bytes()).unwrap();
    }
    direct.factory.tick_to(129_000).unwrap();
    let encoded = direct.save();
    let mut restored = direct.restore(1, &encoded).unwrap();
    assert_eq!(restored.save(), encoded);
    for (now, text) in [
        (141_000, "remove 16 1 0"),
        (144_000, "remove 15 0 0"),
        (150_000, "place 15 0 0 base:cable"),
        (160_000, "remove 13 0 0"),
    ] {
        let expected = direct.command(now, text.as_bytes()).unwrap();
        assert_eq!(restored.command(now, text.as_bytes()).unwrap(), expected);
        assert_eq!(direct.snapshot(), restored.snapshot());
        assert_eq!(direct.save(), restored.save());
    }
}

#[test]
fn malformed_or_overcharged_records_cannot_partially_replace_a_live_grid() {
    let mut live = Blocks::new().unwrap();
    live.command(0, b"place 0 0 0 base:generator").unwrap();
    live.command(0, b"fuel 0 0 0 base:coal 1").unwrap();
    let saved = live.save();
    let a = BlockPos::new(15, 0, 0);
    let b = BlockPos::new(16, 0, 0);
    for (pos, name, energy) in [
        (a, "base:cable", 0),
        (b, "base:unknown", 0),
        (b, "base:cable", 1),
        (b, "base:solar_panel_t1", 1),
        (b, "base:generator", u64::MAX),
        (b, "base:battery", u64::MAX),
    ] {
        let mut w = Writer::new();
        w.u64(75).u32(2).pos(a).str("base:cable").u64(0);
        w.pos(pos).str(name).u64(energy);
        assert!(live.restore(1, &w.finish()).is_err(), "{name}");
        assert_eq!(live.save(), saved);
    }
    assert!(live.restore(1, &saved[..saved.len() - 1]).is_err());
    assert!(live.restore(1, &[saved.as_slice(), &[0]].concat()).is_err());
    assert!(live.restore(2, &saved).is_err());
}

#[test]
fn power_block_bounds_follow_world_horizontal_limit() {
    let live = Blocks::new().unwrap();
    let edge = from_i64(mw_world::HORIZONTAL_LIMIT).unwrap();
    assert!(check(BlockPos::new(40_000_000, 0, -40_000_000)).is_ok());
    assert!(check(BlockPos::new(edge, 0, -edge)).is_ok());
    assert!(check(BlockPos::new(Coord::MIN, 0, 0)).is_err());
    assert!(check(BlockPos::new(0, 0, Coord::MIN)).is_err());
    for bad in [
        &format!("place {} 0 0 base:cable", -edge - 1),
        "place 99999999999999 0 0 base:cable",
        "place nan 0 0 base:cable",
        "place inf 0 0 base:cable",
    ] {
        assert!(live.parse_command(bad.as_bytes()).is_err());
    }
}
