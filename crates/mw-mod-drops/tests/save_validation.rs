//! #2487 掉落物存档：7 件堆叠往返、三次连续重开零速度/数量漂移、坏档与重复编号拒绝。
mod common;

use common::{dyed, items, plain, sys};
use mw_mod_drops::{DropLocation, DropsDomain, DropsRead, DropsStage, DropsSystem, Intent};
use mw_runtime::action::{Domain, Stage};
use mw_runtime::System;

#[test]
fn seven_item_drop_survives_three_consecutive_reloads_without_drift() {
    let mut s = sys();
    let loc = DropLocation::in_space("base:main", 4);
    let id = s
        .spawn_in(
            loc.clone(),
            [2.5, 4.0, -1.5],
            [1.25, -0.5, 0.75],
            0,
            7,
            0.45,
        )
        .unwrap();
    let data_bytes = dyed("stone", 9).data;
    let _ = plain("stone");
    let mut stage = DropsStage::default();
    let c = DropsDomain::check(
        &s,
        &Intent::Spawn {
            pos: [3.0, 5.0, 0.0],
            vel: [0.0, -1.0, 0.5],
            key: dyed("stone", 9),
            count: 3,
            delay_ms: 250,
        },
    )
    .unwrap();
    DropsDomain::apply(&s, &mut stage, &c.plan).unwrap();
    s.command_as(1, 0, &stage.encode()).unwrap();

    let expected_snap = s.snapshot();
    let expected_loc = s.location_of(id);
    let expected_version = s.version();
    assert_eq!(expected_version, 3);
    let first_bytes = s.save();

    let mut cur = s;
    for cycle in 1..=3 {
        let saved = cur.save();
        assert_eq!(
            saved, first_bytes,
            "cycle {cycle} bytes must stay identical"
        );
        cur = DropsSystem::empty()
            .with_items(items())
            .restore(expected_version, &saved)
            .unwrap();
        let snap = cur.snapshot();
        assert_eq!(snap.drop_count, expected_snap.drop_count);
        assert_eq!(snap.total_spawned, expected_snap.total_spawned);
        assert_eq!(snap.total_picked, expected_snap.total_picked);
        let d = cur.get(id).unwrap();
        let raw = cur.iter().find(|x| x.id == id).unwrap();
        assert_eq!(d.count, 7);
        assert_eq!(raw.vel, [1.25, -0.5, 0.75]);
        assert_eq!(d.pos, [2.5, 4.0, -1.5]);
        assert_eq!(d.delay_ms, 450);
        assert_eq!(cur.location_of(id), expected_loc);
        // 核对附加数据未被丢弃或篡改。
        let tagged = cur.iter().find(|x| x.count == 3).unwrap();
        assert_eq!(cur.get(tagged.id).unwrap().key.data, data_bytes);
    }
}

#[test]
fn v3_locs_rejects_duplicate_ids_unknown_version_and_corrupt_counts() {
    let mut s = sys();
    let loc = DropLocation::in_space("base:main", 7);
    let id = s
        .spawn_in(loc.clone(), [0.5, 3.0, 0.5], [0.0; 3], 0, 7, 0.0)
        .unwrap();
    let bytes = s.save();
    assert_eq!(s.version(), 3);

    // 未知版本拒绝。
    assert!(s.restore(99, &bytes).is_err());

    // 构造重复 id 的 v3 locs 表：把末尾表项数改为 2 并再追加一条相同 id 记录。
    let mut dup = bytes.clone();
    let entry_tail = {
        let mut e = Vec::new();
        e.extend(id.to_le_bytes());
        e.extend((loc.dim.len() as u16).to_le_bytes());
        e.extend(loc.dim.as_bytes());
        e.push(1);
        e.extend(7u32.to_le_bytes());
        e.extend((loc.frame.len() as u16).to_le_bytes());
        e.extend(loc.frame.as_bytes());
        e
    };
    let pos = dup
        .windows(entry_tail.len())
        .rposition(|w| w == entry_tail.as_slice())
        .expect("should find v3 entry tail");
    let count_pos = pos - 4;
    dup[count_pos..pos].copy_from_slice(&2u32.to_le_bytes());
    dup.extend(&entry_tail);
    assert!(
        DropsSystem::empty()
            .with_items(items())
            .restore(3, &dup)
            .is_err(),
        "duplicate id in v3 locs must be rejected"
    );

    // 越界 locs 数量拒绝。
    let mut huge = bytes.clone();
    huge[count_pos..pos].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(DropsSystem::empty()
        .with_items(items())
        .restore(3, &huge)
        .is_err());

    // 截断与多余字节拒绝。
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(s.restore(3, &extra).is_err());
    assert!(s.restore(3, &bytes[..bytes.len() - 1]).is_err());
}
