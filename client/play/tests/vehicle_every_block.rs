//! 每一种能打开窗口的方块都放上车开一趟，停车后还是它；只有单台就超过载具上限的整机可以拒绝。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, idle, park, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_fleet::MOST;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::path::PathBuf;

const SPOT: [i32; 3] = [0, 1, -2];
const DIRS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-riders-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    (dir, y)
}

/// 从这一格连出去的整机有多少格：只数 `name` 自己和它的机身。
fn connected(y: &Yard, from: BlockPos, name: &str) -> usize {
    let mine = |at: BlockPos| {
        let def = y.game.block(at).and_then(|b| y.game.registry().def(b));
        def.is_some_and(|d| d.name == name || d.name.starts_with("base:body_"))
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![from];
    while let Some(at) = todo.pop() {
        for d in DIRS {
            let n = at.offset(d);
            if mine(n) && seen.insert(n) {
                todo.push(n);
            }
        }
    }
    seen.len()
}

/// 外伸支架伸多远。最长的整机有二十来格，窄车驮着它会翻，那是对的，这里不测。
const ARM: i32 = 11;

/// 五乘五的空甲板，外面一圈支架，四角和四边中间都有轮子；地面铺平铺宽。
fn wide(y: &mut Yard) {
    bare(y);
    for x in -18i32..=18 {
        for z in -18i32..=18 {
            y.set(CORE.offset([x, -2, z]), "base:stone");
            let (far, near) = (x.abs().max(z.abs()), x.abs().min(z.abs()));
            for h in -1..6 {
                let part = match h {
                    -1 if far == ARM && (near == ARM || near == 0) => "base:vehicle_wheel",
                    0 if far == ARM || (near == 0 && far > 2 && far < ARM) => "base:planks",
                    _ if h <= 0 && far <= 2 && !(h == -1 && near == 2) => continue,
                    _ => "base:air",
                };
                y.set(CORE.offset([x, h, z]), part);
            }
        }
    }
    y.run(&idle(), 2);
}

#[test]
fn every_block_with_a_window_rides_along_and_comes_back() {
    let (dir, mut y) = yard("all");
    wide(&mut y);
    let blocks = y.game.registry();
    let ids = (0..blocks.len() as u32).map(BlockId);
    let kinds: Vec<_> = ids
        .filter_map(|id| {
            let def = blocks.def(id)?;
            let first = def.state.is_none_or(|s| s.first == id);
            let fill = matches!(blocks.body(id), Some(mw_world::Body::Fill(_)));
            let core = def.name.starts_with("base:vehicle_core");
            (def.usable && first && !fill && !core).then(|| (id, def.name.clone()))
        })
        .collect();
    let mut core = CORE;
    let mut rode = 0;
    let mut too_big = Vec::new();
    let mut changed = Vec::new();
    for (id, name) in &kinds {
        let id = *id;
        y.game.set_block(core.offset(SPOT), id);
        y.run(&idle(), 2);
        if y.game.block(core.offset(SPOT)) != Some(id) {
            continue; // 单独放不住，或立刻换了样子。
        }
        // 上一种留在原地的，清场时可能洒了东西。
        let before = y.game.loose_items().count();
        let key = y.game.launch_vehicle(core);
        let key = match key {
            Ok(key) => key,
            Err(e) => {
                // 只有单台就比整辆载具上限还大的机器可以被拒绝，拒绝时世界不变。
                let size = connected(&y, core.offset(SPOT), name);
                assert!(size > MOST, "{name}：{e}，它只有 {size} 格");
                assert_eq!(y.game.block(core.offset(SPOT)), Some(id), "{name}");
                assert!(y.game.vehicles().is_empty(), "{name}");
                y.set(core.offset(SPOT), "base:air");
                y.run(&idle(), 2);
                assert_eq!(connected(&y, core, name), 0, "{name} 整台拆掉了");
                too_big.push(name.clone());
                continue;
            }
        };
        y.run(&idle(), 3);
        y.game.leave_vehicle();
        let [a, b, c] = SPOT;
        let aboard = y.game.space_block(key, BlockPos::new(a, b, c));
        if aboard == Some(id) {
            rode += 1;
        }
        y.run(&idle(), 2);
        let loose = y.game.loose_items().count();
        assert_eq!(loose, before, "{name}：没有掉出多余的东西");
        core = park(&mut y, key);
        y.run(&idle(), 2);
        if aboard == Some(id) {
            let back = y.game.block(core.offset(SPOT));
            let same = back.and_then(|b| y.game.registry().def(b)).map(|d| &d.name);
            // 亮着、忙着、备好了的样子会自己变，名字是在后面加一段。
            let alike = |a: &str, b: &str| {
                let rest = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.starts_with('_'));
                a == b || rest(a, b) || rest(b, a)
            };
            if !same.is_some_and(|s| alike(s, name)) {
                changed.push((name.clone(), same.cloned()));
            }
        } else {
            println!("留在原地：{name}");
        }
        assert!(y.game.vehicles().is_empty(), "{name}");
        // 整块场地清掉，换下一种。
        for h in 1..24 {
            for x in -20..=20 {
                for z in -20..=20 {
                    let at = core.offset([x, h, z]);
                    if y.game.block(at) != Some(mw_world::AIR) {
                        y.set(at, "base:air");
                    }
                }
            }
        }
        y.run(&idle(), 2);
        let feet = Vec3::new(0.5, FLOOR as f32 + 30.0, 16.5);
        y.game.player_mut().teleport(feet);
    }
    println!("跟着走的 {rode} 种，太大的 {too_big:?}");
    assert!(changed.is_empty(), "停车后还是它：{changed:?}");
    assert!(too_big.len() <= 3, "{too_big:?}");
    assert!(rode > 300, "{rode}");
    drop(y); // 先退出存好，再删目录。
    let _ = std::fs::remove_dir_all(dir);
}
