//! 零散物流（后期）内容组玩法验收：读分片，驱动 `logistics_misc_later`。
//! 期望值由 Issue 说明列独立推导：36 项名单、10 件 60 秒、4,000 毫升段、
//! 27 格 500 毫秒 6 格、缓冲箱 64/128/256/576 与每秒 4/8/16/32、长途延迟距离乘 10 毫秒。

use mw_logistics::logistics_misc_later::*;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::tier::Heat;
use mw_logistics::Stack;
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn entry_line(text: &str, id: &str) -> String {
    text.lines()
        .find(|l| l.contains(&format!("\"id\": \"{id}\"")))
        .unwrap()
        .to_owned()
}

fn st(item: u32, count: u32) -> Stack {
    Stack { item, count }
}

#[test]
fn shard_ids_equal_plan() {
    let shard = data("shards/logistics-misc-later/shard.json");
    let plan = data("shard-plan.json");
    assert_eq!(shard_ids(&shard), plan_ids(&plan, "logistics-misc-later"));
    assert_eq!(shard_ids(&shard).len(), 36);
    assert!(data("shards/logistics-misc-later/README.md").contains("待设计"));
    assert!(entry_line(&shard, "base:filter_card_wide")
        .contains(&format!("\"list_max\": {WIDE_CARD_MAX}")));
    assert!(entry_line(&shard, "base:chest_vacuum").contains(&format!("\"slots\": {VACUUM_SLOTS}")));
    for t in 0..4 {
        let e = entry_line(&shard, &format!("base:buffer_chest_t{t}"));
        assert!(e.contains(&format!("\"groups\": {}", BUFFER_GROUPS[t])));
        assert!(e.contains(&format!("\"release_per_second\": {}", BUFFER_PER_S[t])));
    }
}

#[test]
fn snapshot_and_wide_cards() {
    let mut c = ListCard::new(WIDE_CARD_MAX);
    let kinds: Vec<u32> = (0..40).collect();
    assert_eq!(c.snapshot(&kinds, false), (36, 4));
    assert_eq!(c.items().len(), 36);
    assert!(c.contains(35) && !c.contains(36));
    let mut s = ListCard::new(3);
    assert_eq!(s.snapshot(&[1, 2], false), (2, 0));
    // 合并追加：重复的不算，装不下的丢弃。
    assert_eq!(s.snapshot(&[2, 3, 4], true), (1, 1));
    assert_eq!(s.items(), &[1, 2, 3]);
    // 不合并则换掉旧名单。
    assert_eq!(s.snapshot(&[9], false), (1, 0));
    assert_eq!(s.items(), &[9]);
}

#[test]
fn bench_crafts_all_or_nothing() {
    let mut chest = Chest::new(4, 64);
    chest.give(st(1, 5));
    chest.give(st(2, 1));
    let inputs = [st(1, 2), st(2, 2)];
    // 物品 2 不够：什么都不动。
    assert!(!craft(&mut [&mut chest], 0, &inputs, st(9, 1)));
    assert_eq!((chest.count_of(1), chest.count_of(2)), (5, 1));
    chest.give(st(2, 1));
    assert!(craft(&mut [&mut chest], 0, &inputs, st(9, 1)));
    assert_eq!(
        (chest.count_of(1), chest.count_of(2), chest.count_of(9)),
        (3, 0, 1)
    );
}

#[test]
fn linked_bench_pulls_from_several_and_outputs_to_one() {
    let (mut a, mut b, mut out) = (Chest::new(2, 64), Chest::new(2, 64), Chest::new(2, 64));
    a.give(st(1, 3));
    b.give(st(1, 2));
    b.give(st(2, 4));
    assert!(craft(
        &mut [&mut a, &mut b, &mut out],
        2,
        &[st(1, 5), st(2, 4)],
        st(7, 2)
    ));
    assert_eq!((a.total(), b.total(), out.count_of(7)), (0, 0, 2));
    // 成品放不下：整批退回。
    let (mut src, mut full) = (Chest::new(1, 64), Chest::new(1, 1));
    src.give(st(1, 4));
    full.give(st(5, 1));
    assert!(!craft(&mut [&mut src, &mut full], 1, &[st(1, 4)], st(7, 1)));
    assert_eq!((src.count_of(1), full.count_of(5)), (4, 1));
    assert!(!craft(&mut [&mut src], 3, &[], st(7, 1)));
}

#[test]
fn bin_confirms_and_recovers_last_ten_for_a_minute() {
    let mut bin = DisposalBin::default();
    assert_eq!(bin.dispose(0, st(1, 1), false), Err(NotConfirmed));
    assert!(bin.recover(0).is_empty());
    for i in 0..12u32 {
        bin.dispose(u64::from(i) * 1_000, st(i, 1), true).unwrap();
    }
    // 12 次投入，只有最近 10 次（物品 2 至 11）可取回；59,999 毫秒时最早一次（t=2,000）也在窗口内。
    let back = bin.recover(2_000 + 59_999);
    assert_eq!(back.len(), 10);
    assert_eq!(back[0].item, 11);
    assert_eq!(back[9].item, 2);
    assert!(bin.recover(2_000).is_empty(), "taken back already");
    // 恰满 60,000 毫秒就取不回。
    bin.dispose(0, st(5, 2), true).unwrap();
    assert!(bin.recover(60_000).is_empty());
}

#[test]
fn sink_counts_loss() {
    let mut s = DisposalSink::default();
    assert_eq!(s.pour(1, 500, false), Err(NotConfirmed));
    s.pour(1, 500, true).unwrap();
    s.pour(2, 300, true).unwrap();
    s.pour(1, 200, true).unwrap();
    assert_eq!(
        (s.lost_ml(), s.lost_of(1), s.lost_of(2), s.lost_of(3)),
        (1000, 700, 300, 0)
    );
}

#[test]
fn vacuum_pulls_in_range_and_stops_when_full() {
    let mut v = VacuumChest::new(64, 0);
    let mut drops = vec![
        ([6, 0, -6], st(1, 10)),
        ([7, 0, 0], st(1, 10)),
        ([0, 0, 0], st(2, 20)),
    ];
    assert_eq!(v.run(499, [0, 0, 0], &mut drops), 0);
    assert_eq!(v.run(500, [0, 0, 0], &mut drops), 30);
    assert_eq!(drops, vec![([7, 0, 0], st(1, 10))]);
    // 过滤卡限定品种。
    v.filter = Some({
        let mut c = ListCard::new(9);
        c.snapshot(&[3], false);
        c
    });
    let mut more = vec![([1, 1, 1], st(2, 5)), ([1, 1, 1], st(3, 5))];
    assert_eq!(v.run(1000, [0, 0, 0], &mut more), 5);
    assert_eq!(more, vec![([1, 1, 1], st(2, 5))]);
    // 满了就停吸，掉落物留在地上。
    let mut tiny = VacuumChest::new(1, 0);
    let mut many: Vec<_> = (0..40).map(|i| ([0, 0, 0], st(i, 1))).collect();
    assert_eq!(tiny.run(500, [0, 0, 0], &mut many), 27);
    assert_eq!(many.len(), 13);
}

#[test]
fn display_icons_first_nine_kinds() {
    let mut c = Chest::new(DISPLAY_SLOTS, 64);
    assert_eq!(DISPLAY_SLOTS, 24);
    for i in 0..12 {
        c.give(st(i % 11, 1));
    }
    let icons = front_icons(&c);
    assert_eq!(icons.len(), 9);
    assert_eq!(icons, (0..9).collect::<Vec<u32>>());
}

#[test]
fn blast_models() {
    assert_eq!(Model::Plain.blast_outcome(), BlastOutcome::Scatters);
    assert_eq!(Model::Blast.blast_outcome(), BlastOutcome::Intact);
    assert!(Model::Blast.can_link(Model::Blast));
    assert!(!Model::Blast.can_link(Model::Plain));
    assert!(!Model::Plain.can_link(Model::Blast));
    assert_eq!(blast_chest(64).slots().len(), 54);
    assert_eq!(blast_tank().capacity(), 36_000);
    assert_eq!(BLAST_TANK_RATING, Heat::Warm);
}

#[test]
fn buffer_chest_capacity_and_rate() {
    assert!(BufferChest::new(4, 0).is_none());
    for (tier, cap) in [(0, 64), (1, 128), (2, 256), (3, 576)] {
        let mut b = BufferChest::new(tier, 0).unwrap();
        assert_eq!(b.capacity(), cap);
        assert_eq!(b.give(st(1, 1000)), cap);
    }
    // 单品种堆叠 64：用多品种把箱子装满，再看放出速率。
    for (tier, per_s) in [(0u8, 4u32), (1, 8), (2, 16), (3, 32)] {
        let mut b = BufferChest::new(tier, 0).unwrap();
        for k in 0..9 {
            b.give(st(k, 64));
        }
        let mut down = Chest::new(20, 64);
        assert_eq!(b.run(1_000, &mut down), per_s, "tier {tier}");
        assert_eq!(b.run(2_000, &mut down), per_s);
        assert_eq!(b.total() + 2 * per_s, 64 * [1, 2, 4, 9][usize::from(tier)]);
    }
}

#[test]
fn buffer_chest_keeps_what_downstream_refuses() {
    let mut b = BufferChest::new(1, 0).unwrap();
    b.give(st(1, 20));
    let mut full = Chest::new(1, 2);
    assert_eq!(b.run(1_000, &mut full), 2);
    assert_eq!(b.total(), 18);
}
