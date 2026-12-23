//! 区域建造器的移动、铺线与机器配置复制。期望值按规则手算：一型每秒 20 块、单块耗能 10；
//! 移动 = 原处清除 + 新处放置，各一条撤销记录；铺线每格耗料 1，端点只连一侧、直段两侧相对、转角成直角。

mod support;

use mw_mod_gear::host::{AreaHost, AreaStop, MachineSettings, RouteShape};
use mw_mod_gear::GearSystem;
use mw_runtime::Coord;
use mw_runtime::System;
use support::MemArea;

fn setup() -> GearSystem {
    let mut s = GearSystem::empty();
    s.command(0, b"area_build 1 l1").unwrap();
    s
}

const PAIR: Option<[[Coord; 3]; 2]> = Some([[0, 0, 0], [1, 0, 0]]);

fn world() -> MemArea {
    let mut w = MemArea::with(10, 9999);
    w.blocks.insert([0, 0, 0], 7);
    w.blocks.insert([1, 0, 0], 7);
    w
}

#[test]
fn move_clears_then_places_and_undoes_in_two_steps() {
    let (mut s, mut w) = (setup(), world());
    let r = s.area_move(1, PAIR, [5, 0, 0], 1000, &mut w).unwrap();
    // 清除 2 格 + 放置 2 格：4 次处理、耗能 40、用时 100 + 100 毫秒。
    assert_eq!(
        (r.done, r.changed, r.energy_used, r.elapsed_ms),
        (4, 4, 40, 200)
    );
    assert_eq!(
        w.blocks.keys().copied().collect::<Vec<_>>(),
        [[5, 0, 0], [6, 0, 0]]
    );
    assert_eq!((w.bag[&7], w.energy), (10, 9959));
    let v = s.snapshot().later.area;
    assert_eq!((v.undo_depth, v.clip_dims), (2, None));
    assert_eq!(s.area_undo(&mut w), Ok(2));
    assert_eq!(s.area_undo(&mut w), Ok(2));
    assert_eq!(
        w.blocks.keys().copied().collect::<Vec<_>>(),
        [[0, 0, 0], [1, 0, 0]]
    );
    assert_eq!(w.bag[&7], 10);
}

#[test]
fn move_handles_overlap_budget_and_space() {
    let (mut s, mut w) = (setup(), world());
    s.area_move(1, PAIR, [1, 0, 0], 1000, &mut w).unwrap();
    assert_eq!(
        w.blocks.keys().copied().collect::<Vec<_>>(),
        [[1, 0, 0], [2, 0, 0]]
    );
    // 预算 50 毫秒只够 1 格，选区 2 格：整单拒绝。
    let mut w = world();
    assert!(s.area_move(1, PAIR, [5, 0, 0], 50, &mut w).is_err());
    assert_eq!(w.blocks.len(), 2);
    // 背包只能收 1 个：清除到一半停下，不再放置。
    let mut w = world();
    w.bag_room.insert(7, 1);
    let r = s.area_move(1, PAIR, [5, 0, 0], 1000, &mut w).unwrap();
    assert_eq!(r.stop, Some(AreaStop::Space { remaining: 1 }));
    assert_eq!(w.blocks.keys().copied().collect::<Vec<_>>(), [[1, 0, 0]]);
}

#[test]
fn route_shapes_stock_and_obstacles() {
    let path = [[0, 0, 0], [3, 0, 0], [3, 0, 2]];
    let (mut s, mut w) = (setup(), MemArea::with(99, 9999));
    let r = s.area_route(1, &path, 7, &mut w).unwrap();
    // 6 格：端点、直、直、转角、直、端点；耗料 6、耗能 60。
    let shapes: Vec<_> = r.placed.iter().map(|c| c.shape).collect();
    let (e, st, c) = (RouteShape::End, RouteShape::Straight, RouteShape::Corner);
    assert_eq!(shapes, [e, st, st, c, st, e]);
    assert_eq!(
        (r.placed[3].links, r.stopped_at, r.energy_used),
        (18, None, 60)
    );
    assert_eq!((w.count(7), w.bag[&7], w.energy), (6, 93, 9939));
    assert_eq!(s.area_undo(&mut w), Ok(6));
    assert_eq!((w.blocks.len(), w.bag[&7]), (0, 99));
    // 缺料：只有 4 块，停在第 5 格 (3,0,1)。
    let mut w = MemArea::with(4, 9999);
    let r = s.area_route(1, &path, 7, &mut w).unwrap();
    assert_eq!(
        (r.placed.len(), r.stopped_at, r.energy_used),
        (4, Some([3, 0, 1]), 40)
    );
    // 缺能量：能量 25 只够 2 格。
    let mut w = MemArea::with(99, 25);
    assert_eq!(s.area_route(1, &path, 7, &mut w).unwrap().placed.len(), 2);
    // 遇到已有方块：第 3 格 (2,0,0) 被占，停在那里。
    let mut w = MemArea::with(99, 9999);
    w.blocks.insert([2, 0, 0], 3);
    let r = s.area_route(1, &path, 7, &mut w).unwrap();
    assert_eq!((r.placed.len(), r.stopped_at), (2, Some([2, 0, 0])));
    // 斜线、过长、未加载、方块编号 0：拒绝，世界不变。
    let mut w = MemArea::with(99, 9999);
    w.unloaded.insert([1, 0, 0]);
    for (p, b) in [
        (vec![[0, 0, 0], [1, 1, 0]], 7),
        (vec![[0, 0, 0], [5000, 0, 0]], 7),
        (path.to_vec(), 7),
        (path.to_vec(), 0),
    ] {
        assert!(s.area_route(1, &p, b, &mut w).is_err());
    }
    assert_eq!((w.blocks.len(), w.bag[&7]), (0, 99));
}

#[test]
fn machine_config_copies_settings_only() {
    let (mut s, mut w) = (setup(), MemArea::with(0, 0));
    let cfg = MachineSettings {
        faces: [1, 2, 3, 4, 5, 6],
        tier: 2,
        filter: vec!["a".into(), "b".into()],
    };
    let other = MachineSettings {
        faces: [0; 6],
        tier: 1,
        filter: vec![],
    };
    w.machines.insert([4, 4, 4], (cfg.clone(), 3));
    w.machines.insert([9, 9, 9], (other, 5));
    assert!(s.area_config_paste([9, 9, 9], &mut w).is_err());
    assert!(s.area_config_copy([0, 0, 0], &w).is_err());
    assert_eq!(s.area_config_copy([4, 4, 4], &w), Ok(cfg.clone()));
    // 粘贴只改配置：目标的内部物品仍是 5，原机器不变。
    s.area_config_paste([9, 9, 9], &mut w).unwrap();
    assert_eq!(w.machines[&[9, 9, 9]], (cfg.clone(), 5));
    assert_eq!(w.machines[&[4, 4, 4]], (cfg.clone(), 3));
    assert!(s.area_config_paste([0, 0, 0], &mut w).is_err());
    assert_eq!(s.snapshot().later.area.config, Some(cfg));
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    assert_eq!(w.energy(), 0);
}
