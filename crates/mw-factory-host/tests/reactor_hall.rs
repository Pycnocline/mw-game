//! 反应堆厂房（单机与服务端共用 `FactoryState`）：大堆芯在封闭、排风够的厂房里才能开满。
//!
//! 手算：
//! - 满盘满功率每秒 32,000 毫升蒸汽；露天限在千分之 250，每秒 8,000 毫升。
//! - 控制棒全程 100 秒，所以从停堆走 100 秒必到上限；从满功率降到四分之一要 75 秒。
//! - 厂房内净空 25×25×25 = 15,625 格，扣掉池子外壳等一千多格，在一万到一万五之间；
//!   一台排风扇管 5,000 格，要 3 台，2 台不够。

mod grand_kit;

use grand_kit::{at, Site, FRESH, POOL, STEAM, WATER};
use mw_world::{BlockPos, AIR};

const LOW: [i32; 3] = [-13, -16, -4];
const HIGH: [i32; 3] = [13, 10, 22];
const VENTS: [[i32; 3]; 3] = [[-4, 10, 9], [0, 10, 9], [4, 10, 9]];
const TERMINAL: [i32; 3] = [12, 1, 0];

/// 一秒一秒地走，每秒把蒸汽取空、水和燃料加满，返回最后一秒的蒸汽毫升数。
fn steam_after(s: &mut Site, seconds: u32) -> u32 {
    let water = s.state.industry.shop.fluid_id("water").unwrap();
    let mut last = 0;
    for _ in 0..seconds {
        for d in STEAM {
            s.machine(d, |m| m.tanks_out[0].write().unwrap().drain(u32::MAX));
        }
        last = 0;
        // 一个口装不下一秒的满功率，分十次。
        for _ in 0..10 {
            for d in WATER {
                s.machine(d, |m| {
                    let mut tank = m.tanks_in[0].write().unwrap();
                    let room = tank.space();
                    tank.fill(water, room).unwrap();
                });
            }
            s.flush();
            s.state.advance(100).unwrap();
            for d in STEAM {
                let out = s.machine(d, |m| m.tanks_out[0].write().unwrap().drain(u32::MAX));
                last += out.map_or(0, |(_, n)| n);
            }
        }
    }
    last
}

fn site() -> Site {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.rods(64 * 9);
    s
}

fn enclose(s: &mut Site, vents: usize) {
    for x in LOW[0]..=HIGH[0] {
        for y in LOW[1]..=HIGH[1] {
            for z in LOW[2]..=HIGH[2] {
                let d = [x, y, z];
                if (0..3).any(|i| d[i] == LOW[i] || d[i] == HIGH[i]) {
                    s.put(at(d), "plant_wall");
                }
            }
        }
    }
    for d in &VENTS[..vents] {
        s.put(at(*d), "plant_exhaust");
    }
    // 蒸汽管直接穿墙，不算漏。
    for x in -14..=-10 {
        s.put(at([x, 0, 6]), "fluid_pipe_t7");
    }
    // 送乏燃料的物料管也一样。
    s.put(at([13, 1, 6]), "pipe_t3");
    s.put(at(TERMINAL), "plant_terminal_reactor");
    s.flush();
}

fn remove(s: &mut Site, pos: BlockPos) {
    s.world.set_block(pos, AIR);
    s.flush();
}

#[test]
fn unsheltered_keeps_the_core_at_a_quarter() {
    let mut s = site();
    assert_eq!(steam_after(&mut s, 101), 8_000);
    assert_eq!(s.state.powerplants.shelter(POOL), Some(false));
    // 窗口说明为什么开不满。
    assert_eq!(s.state.machine_window(POOL, 0).unwrap().reason, 7);
}

#[test]
fn a_sealed_and_vented_hall_lets_it_run_full_and_a_hole_brings_it_back_down() {
    let mut s = site();
    enclose(&mut s, 3);
    // 管道占着第一个蒸汽口，汽先流进管道，所以只看上限和其余口。
    remove(&mut s, at([-10, 0, 6]));
    assert_eq!(steam_after(&mut s, 101), 32_000);
    let view = s.state.plant_view(at(TERMINAL)).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    assert_eq!(s.state.powerplants.shelter(POOL), Some(true));
    remove(&mut s, at([13, 3, 9]));
    assert_eq!(steam_after(&mut s, 77), 8_000);
    s.put(at([13, 3, 9]), "plant_glass");
    assert_eq!(steam_after(&mut s, 77), 32_000);
}

#[test]
fn too_few_vents_do_not_count() {
    let mut s = site();
    enclose(&mut s, 2);
    steam_after(&mut s, 5);
    let view = s.state.plant_view(at(TERMINAL)).unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(view.missing.len(), 1);
    assert_eq!(s.state.powerplants.shelter(POOL), Some(false));
}

#[test]
fn the_hall_leaves_the_ports_of_the_core_alone() {
    let mut s = site();
    enclose(&mut s, 3);
    // 堆芯已经装满一盘，再放进去的燃料棒要原样留在口里。
    steam_after(&mut s, 5);
    s.rods(20);
    steam_after(&mut s, 5);
    let fresh = s.item("fission_rod_fresh");
    assert_eq!(s.machine(FRESH, |m| m.input.count(fresh)), 20);
}
