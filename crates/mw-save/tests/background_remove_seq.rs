//! 删除带单调序号：“删、重建、再删”时，第一笔删除的迟到回执不能清掉最后一次删除。

mod background_common;
use background_common::*;
use mw_save::background::{Kick, Saver};
use mw_save::generation::{DirIo, GenStore};
use std::sync::Arc;

#[test]
fn late_ack_of_first_removal_keeps_the_last_one() {
    let dir = temp("remove-seq");
    let mut s = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.put_domain("page", vec![7; 8]);
    tx.put_domain_in("base-nether", "page", vec![7; 8]);
    tx.commit(0).unwrap();
    let sw = Switches::default();
    let io = GateIo {
        inner: DirIo::new(&dir).unwrap(),
        sw: sw.clone(),
    };
    let mut sv = Saver::new(GenStore::open(io).unwrap());

    sw.set_hold(true);
    sv.stage_remove_domain("page");
    sv.stage_dim_remove("base-nether", "page");
    assert_eq!(sv.kick(&to_saved(), 0), Kick::Sent);
    sw.wait_entered();
    // 第一批在途时重建并排队第二批，再删除。
    sv.stage_domain("page", Arc::from(vec![8u8; 8]));
    sv.stage_dim_domain("base-nether", "page", Arc::from(vec![8u8; 8]));
    assert_eq!(sv.kick(&to_saved(), 0), Kick::Sent);
    sv.stage_remove_domain("page");
    sv.stage_dim_remove("base-nether", "page");
    sw.set_hold(false);
    sv.barrier(&to_saved(), 0).unwrap();

    let store = GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
    let m = store.manifest().unwrap();
    assert!(!m.domains.contains_key("page"));
    assert!(m.dim_domains.is_empty());
}
