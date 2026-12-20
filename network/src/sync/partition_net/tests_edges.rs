//! 名称表字节预算和增量帧数的编码边界。

use super::tests_util::*;
use super::*;
use crate::sync::partition::{HistoryConfig, Op};
use mw_wire::WireActorDelta;

#[test]
fn a_kind_on_the_second_table_page_requires_another_request() {
    let names: Vec<_> = (0..6000).map(|i| format!("base:k{i:04}")).collect();
    let kinds: Vec<_> = names.iter().map(String::as_str).collect();
    let svc = service_with(PartitionConfig::default(), &kinds);
    let mut c = client_with(&kinds);
    svc.grant(P1, A);
    let mut delta = spawn(1, 0);
    if let WireActorDelta::Spawned { kind_slot, .. } = &mut delta {
        *kind_slot = 5999;
    }
    svc.publish(&[Op::Spawn { chunk: A, delta }]);

    // 6,000 个名称加长度字段超过 64 KiB，按报告调度必须能拿到最后一个槽。
    let first = round(&svc, &mut c, &T1, &[A]);
    assert!(first.current.is_empty());
    assert!(first.more == [A] || first.deferred == [A]);
    assert!(c.table_len() > 0 && c.table_len() < 6000);
    assert_eq!(c.local_kind(5999), None);
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    assert_eq!(c.table_len(), 6000);
    assert_eq!(c.mirror().get(1).unwrap().kind_slot, 5999);
    assert_eq!(c.local_kind(5999), Some(5999));
}

#[test]
fn small_frames_split_before_the_wire_count_wraps() {
    let svc = service(PartitionConfig {
        history: HistoryConfig {
            frames_per_chunk: 65_536,
            ..HistoryConfig::default()
        },
        ..PartitionConfig::default()
    });
    svc.grant(P1, A);
    let mut c = client();
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    // 分开发布，65,536 帧合计仍小于 4 MiB。第 65,535 帧创建的实体由末帧移除。
    for id in 1..=32_768 {
        let res = svc.publish(&[spawn_op(A, id, 0)]).unwrap();
        svc.publish(&[Op::Remove { chunk: A, id, res }]);
    }
    assert_eq!(round(&svc, &mut c, &T1, &[A]).more, [A]);
    assert_eq!(c.mirror().synced(A).unwrap().rev, 65_535);
    assert!(c.mirror().get(32_768).is_some());
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    assert_eq!(c.mirror().synced(A).unwrap().rev, 65_536);
    assert!(c.mirror().is_empty());
}

#[test]
fn invalid_catalog_or_unknown_spawn_slot_cannot_publish_a_partial_batch() {
    let names = vec!["base:a".to_owned(); 2];
    assert!(PartitionService::new(PartitionConfig::default(), names, |_| None).is_err());
    let svc = service(PartitionConfig::default());
    svc.grant(P1, A);
    let mut delta = spawn(2, 4);
    if let WireActorDelta::Spawned { kind_slot, .. } = &mut delta {
        *kind_slot = 1;
    }
    assert_eq!(
        svc.publish(&[spawn_op(A, 1, 0), Op::Spawn { chunk: A, delta }]),
        None
    );
    let mut c = client();
    assert_eq!(round(&svc, &mut c, &T1, &[A]).current, [A]);
    assert!(c.mirror().is_empty());
    assert_eq!(svc.publish(&[spawn_op(A, 1, 8)]), Some(1));
}

#[test]
fn empty_chunk_list_can_finish_table_sync_and_late_prefixes_are_harmless() {
    let names: Vec<_> = (0..6000).map(|i| format!("base:k{i:04}")).collect();
    let kinds: Vec<_> = names.iter().map(String::as_str).collect();
    let svc = service_with(PartitionConfig::default(), &kinds);
    let mut c = client_with(&kinds);
    let old = c.request(&[]);
    let page = serve(&svc, &T1, &old, None);
    assert!(round(&svc, &mut c, &T1, &[]).table_pending);
    assert!(!round(&svc, &mut c, &T1, &[]).table_pending);
    assert!(!c.apply(&old, &page).unwrap().table_pending);
    assert_eq!(c.local_kind(5999), Some(5999));
}
