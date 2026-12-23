//! 载具上的箱子、管子和漏斗自己搬东西：出发时管里的货跟着走，存档、停车、挖断都不多不少。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, idle, park, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::path::PathBuf;

/// 左边一条管线从前往后送，右边漏斗把上面箱子里的往前送。
const FROM: [i32; 3] = [-2, 1, -2];
const PIPES: [[i32; 3]; 3] = [[-2, 1, -1], [-2, 1, 0], [-2, 1, 1]];
const TO: [i32; 3] = [-2, 1, 2];
const TOP: [i32; 3] = [2, 2, 1];
const HOPPER: [i32; 3] = [2, 1, 1];
const LOW: [i32; 3] = [2, 1, 0];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-aboard-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    for at in PIPES {
        y.set(CORE.offset(at), "base:pipe_t0");
    }
    for at in [FROM, TO, TOP, LOW] {
        y.set(CORE.offset(at), "base:chest");
    }
    y.set(CORE.offset(HOPPER), "base:hopper");
    y.run(&idle(), 2);
    (dir, y)
}

fn close(dir: PathBuf, y: Yard) {
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}

fn fill(y: &mut Yard, at: BlockPos, mut n: u32) {
    let item = y.item("cobble");
    let c = y.game.chest_at(at).unwrap();
    let mut c = c.write().unwrap();
    let mut slot = 0;
    while n > 0 {
        let part = n.min(50);
        c.set_slot(slot, Some(ItemStack::new(item, part)));
        (n, slot) = (n - part, slot + 1);
    }
}

fn count(y: &mut Yard, at: BlockPos) -> u32 {
    let item = y.item("cobble").0;
    let c = y.game.chest_at(at).expect("箱子");
    let n = c.read().unwrap().count_of(item);
    n
}

fn pouch(key: SpaceKey, d: [i32; 3]) -> BlockPos {
    mw_fleet::pocket(key, BlockPos::new(d[0], d[1], d[2]))
}

fn moving(y: &mut Yard) -> u32 {
    y.game.industry().unwrap().pipes().in_transit()
}

/// 两头箱子里的和管里的。
fn line(y: &mut Yard, spot: impl Fn([i32; 3]) -> BlockPos) -> (u32, u32, u32) {
    let (from, to) = (count(y, spot(FROM)), count(y, spot(TO)));
    (from, moving(y), to)
}

#[test]
fn goods_keep_moving_from_the_ground_to_the_deck_and_back() {
    let (dir, mut y) = yard("line");
    let ground = |d| CORE.offset(d);
    fill(&mut y, ground(FROM), 60);
    fill(&mut y, ground(TOP), 12);
    y.run(&idle(), 60);
    let (from, mid, to) = line(&mut y, ground);
    assert!(from < 60 && mid > 0 && to == 0, "{from} {mid} {to}");

    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.game.leave_vehicle();
    y.run(&idle(), 1);
    let deck = |d| pouch(key, d);
    let (from, mid, to) = line(&mut y, deck);
    assert_eq!(from + mid + to, 60, "出发时：{from} {mid} {to}");
    assert!(mid > 0, "管里的货跟着走");
    assert!(y.game.loose_items().next().is_none(), "出发时没有掉东西");
    y.run(&idle(), 60 * 4);
    let (from, mid, to) = line(&mut y, deck);
    assert_eq!(from + mid + to, 60);
    assert!(to > 0, "车上没接着送：{from} {mid} {to}");
    let low = count(&mut y, deck(LOW));
    assert!(low > 0, "车上的漏斗没动");

    // 存档重开，管里的货还在，接着送。
    y.game.save().unwrap();
    let near = y.game.player().body.pos;
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    let (from, mid, more) = line(&mut y, deck);
    assert_eq!(from + mid + more, 60, "重开后：{from} {mid} {more}");
    assert!(more >= to);
    y.run(&idle(), 60 * 2);

    // 送到一半停车，回到地上接着送完。
    let core = park(&mut y, key);
    y.run(&idle(), 3);
    let back = |d| core.offset(d);
    let (from, mid, to) = line(&mut y, back);
    assert_eq!(from + mid + to, 60, "停车后：{from} {mid} {to}");
    assert!(from > 0 && mid > 0);
    y.run(&idle(), 60 * 16);
    assert_eq!(line(&mut y, back), (0, 0, 60));
    assert_eq!(count(&mut y, back(LOW)), 12);
    close(dir, y);
}

#[test]
fn a_dug_pipe_gives_its_goods_back() {
    let (dir, mut y) = yard("dug");
    fill(&mut y, CORE.offset(FROM), 90);
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.game.leave_vehicle();
    y.run(&idle(), 60 * 3);
    let deck = |d| pouch(key, d);
    let (from, mid, to) = line(&mut y, deck);
    assert_eq!(from + mid + to, 90);
    assert!(mid > 0);
    y.hover(key);
    y.fly(false);
    for _ in 0..200 {
        y.run(&idle(), 1);
    }
    y.dig(key, PIPES[1]);
    y.run(&idle(), 30);
    let (from, mid, to) = line(&mut y, deck);
    let item = y.item("cobble");
    let mine: u32 = y
        .inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| s.count)
        .sum();
    let loose = y.loose(item) + mine;
    assert_eq!((from + to + loose, mid), (90, 0), "{from} {to} {loose}");
    // 断开以后不再送。
    y.run(&idle(), 60);
    let (a, m, b) = line(&mut y, deck);
    assert_eq!((a, m, b), (from, 0, to));
    close(dir, y);
}
