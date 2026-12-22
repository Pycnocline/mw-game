//! `mw-mod-drops` 多空间隔离、v3 位置存档往返与 120 Hz 步进隔离测试。

mod common;

use common::{dyed, items, plain, sys, Flat};
use mw_mod_drops::{DropEnv, DropLocation, DropsRead, DropsSystem, FrameSample};
use mw_runtime::System;

#[test]
fn space_locations_roundtrip_v3_and_isolate_queries_and_ticks() {
    let mut s = sys();
    let s1 = DropLocation::in_space("base:overworld", 1);
    let s2 = DropLocation::in_space("base:overworld", 2);

    let id_ow = s
        .spawn_in(
            DropLocation::overworld(),
            [0.5, 5.0, 0.5],
            [0.0; 3],
            0,
            2,
            0.0,
        )
        .unwrap();
    let id_1 = s
        .spawn_in(s1.clone(), [0.5, 5.0, 0.5], [0.0; 3], 0, 3, 0.0)
        .unwrap();
    let id_2 = s
        .spawn_in(s2.clone(), [0.5, 5.0, 0.5], [0.0; 3], 0, 4, 0.0)
        .unwrap();
    let _ = dyed("stone", 1);
    let _ = plain("stone");

    // 主世界 near 只看到主世界那 2 件，看不到空间 1/2 相同局部坐标的堆。
    assert_eq!(
        s.near([0.5, 5.0, 0.5], 2.0)
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        vec![id_ow]
    );
    assert_eq!(
        s.near_in(&s1, [0.5, 5.0, 0.5], 2.0)
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        vec![id_1]
    );
    assert_eq!(
        s.near_in(&s2, [0.5, 5.0, 0.5], 2.0)
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        vec![id_2]
    );

    // 仅推进空间 1（零重力静止），空间 1 的位置不变，主世界与空间 2 不被误改。
    let zero_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    s.step_in(&s1, 0.5, &zero_env, &Flat, &|_| 64);
    assert_eq!(s.get(id_1).unwrap().pos, [0.5, 5.0, 0.5]);
    assert_eq!(s.get(id_2).unwrap().pos, [0.5, 5.0, 0.5]);
    assert_eq!(s.get(id_ow).unwrap().pos, [0.5, 5.0, 0.5]);

    // 拾取严格隔离。
    let got_s1 = s.collect_in(&s1, [0.5, 5.0, 0.5], 0.05, &mut |_, _| 0);
    assert_eq!(got_s1, vec![(0, 3)]);
    assert!(s.get(id_1).is_none());
    assert_eq!(s.get(id_ow).unwrap().count, 2);
    assert_eq!(s.get(id_2).unwrap().count, 4);

    // 含非普通世界位置时自动使用 v3 存档并完整往返。
    assert_eq!(s.version(), 3);
    let bytes = s.save();
    let restored = DropsSystem::empty()
        .with_items(items())
        .restore(3, &bytes)
        .unwrap();
    assert_eq!(restored.location_of(id_ow), DropLocation::overworld());
    assert_eq!(restored.location_of(id_2), s2);
    assert_eq!(restored.get(id_2).unwrap().count, 4);
}
