//! 从网络包外部使用分区镜像，验证重叠快照、增量与撤权的交错。

use mw_network::sync::{PartMirror, PartPose, PartSnapKey, PartStage, PartTracked};
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

fn key(sub_epoch: u64, stream_epoch: u64, rev: u64, snapshot: u64) -> PartSnapKey {
    PartSnapKey {
        sub_epoch,
        stream_epoch,
        rev,
        snapshot,
    }
}

fn page(id: u64) -> [(u64, PartTracked); 1] {
    let pose = PartPose {
        pos_mm: [0; 3],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let tracked = PartTracked {
        chunk: A,
        res: id,
        seq: id,
        kind_slot: 0,
        pose,
    };
    [(id, tracked)]
}

fn begin(m: &mut PartMirror, k: PartSnapKey, id: u64) {
    assert!(m.begin_snapshot(A, k));
    assert_eq!(m.stage_page(A, k, 0, &page(id)), PartStage::Ok);
}

#[test]
fn older_snapshots_cannot_displace_incoming_or_installed_versions() {
    let mut m = PartMirror::new();
    let fresh = key(3, 4, 5, 7);
    let older = [key(1, 4, 5, 4), key(3, 2, 99, 5), key(3, 4, 4, 6)];
    begin(&mut m, fresh, 1);
    for k in older {
        assert!(!m.begin_snapshot(A, k));
        assert_eq!(m.stage_page(A, k, 1, &page(3)), PartStage::Dropped);
        assert!(!m.install_snapshot(A, k));
    }
    assert!(m.begin_snapshot(A, fresh), "首包重试不丢已暂存的页");
    assert_eq!(m.stage_page(A, fresh, 1, &page(2)), PartStage::Ok);
    assert!(m.install_snapshot(A, fresh));
    for k in older {
        assert!(!m.begin_snapshot(A, k));
    }
    assert_eq!(m.len(), 2);
    let reloaded = key(3, 5, 0, 0);
    assert!(m.begin_snapshot(A, reloaded));
    assert!(m.install_snapshot(A, reloaded));
    assert!(m.is_empty());
    assert_eq!(m.synced(A).unwrap().stream_epoch, 5);
}

#[test]
fn install_rechecks_revision_after_interleaved_frames() {
    let mut m = PartMirror::new();
    let current = key(1, 1, 1, 0);
    begin(&mut m, current, 1);
    assert!(m.install_snapshot(A, current));
    let pending = key(1, 1, 2, 9);
    begin(&mut m, pending, 2);
    assert!(m.apply_frame(A, 1, 1, 2, &[]));
    assert!(m.apply_frame(A, 1, 1, 3, &[]));
    assert!(!m.install_snapshot(A, pending));
    assert_eq!(m.synced(A).unwrap().rev, 3);
    assert!(m.get(1).is_some());
    assert!(m.get(2).is_none());
}

#[test]
fn stale_denials_and_pages_do_not_erase_a_regrant() {
    let mut m = PartMirror::new();
    let old = key(1, 1, 1, 1);
    begin(&mut m, old, 1);
    assert!(m.install_snapshot(A, old));
    let granted = key(3, 1, 2, 2);
    begin(&mut m, granted, 2);
    m.no_access(A, 1);
    assert!(m.is_empty(), "旧订阅的实体仍要清理");
    assert_eq!(m.stage_page(A, old, 1, &page(1)), PartStage::Dropped);
    assert!(!m.install_snapshot(A, old));
    assert!(m.install_snapshot(A, granted));
    m.no_access(A, 1);
    assert_eq!(m.synced(A).unwrap().sub_epoch, 3);
    assert!(m.get(2).is_some());
    m.no_access(A, 3);
    assert!(m.is_empty());
    assert!(!m.begin_snapshot(A, granted));
}
