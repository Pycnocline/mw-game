//! 池式大堆芯与整机汽轮机组在工厂里运转（单机与服务端共用 `FactoryState`）。
//!
//! 手算：
//! - 控制棒每毫秒走一格，全程 100,000 格；满功率时一件组件每毫秒放 100,000 份热，1 毫升蒸汽要
//!   200,000 份。64 件从停堆升 10,000 毫秒，放热 64 × 10,000 × 10,001 ÷ 2 = 3,200,320,000 份，
//!   合 16,001 毫升蒸汽，用掉等量的水；四个 14,000 毫升的进水口剩 39,999 毫升。
//! - 只放 20 根燃料棒：每 9 根拼一件，装两件，剩 2 根留在口里。
//! - 机组四个进汽口各 8,000 毫升，共 32,000 毫升，正好满汽一秒：每毫升 450 毫单位，发 14,400,000
//!   毫单位；九成变回水，28,800 毫升。
//! - 余热：32,000 毫升蒸汽带 16,000 单位热，发走 14,400，剩 1,600 单位，正好把 1,600 毫升冷水烧成温水。
//!   半汽时效率降到 67.5%：16,000 毫升带 8,000，发走 5,400，剩 2,600。
//! - 单根七档流体管每秒 8,000 毫升，所以只接一根时机组稳定在 8,000 × 450 ÷ 1000 = 3,600 单位/秒。

mod grand_kit;

use grand_kit::{at, Site, COLD, FRESH, INLETS, OUTLETS, STEAM, WARM, WATER};
use mw_world::{BlockAccess, BlockRegistry};

#[test]
fn a_full_pool_makes_the_same_steam_at_every_step() {
    for step in [10, 50, 250, 1_000] {
        let mut s = Site::open();
        s.pool(&STEAM);
        s.wake(1);
        s.rods(64 * 9);
        for d in WATER {
            s.fill(d, "water", 14_000);
        }
        s.run(step, 10_000);
        assert_eq!(
            (s.tanks(&STEAM), s.tanks(&WATER)),
            (16_001, 39_999),
            "步长 {step}"
        );
    }
}

#[test]
fn rods_go_in_nine_at_a_time_and_the_grid_lights_up() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    s.run(100, 1_000);
    let grid = |s: &Site| s.world.block(at([3, -12, 9])).unwrap();
    let dress = |s: &mut Site| {
        for (pos, id) in s.state.take_block_edits(&s.world) {
            s.world.set_block(pos, id);
        }
        s.flush();
        assert_eq!(s.state.powerplants.count(), 1);
    };
    dress(&mut s);
    assert_eq!(Some(grid(&s)), s.reg.lookup("base:pool_core_grid_t6_ready"));
    s.rods(20);
    s.run(100, 1_000);
    let fresh = s.item("fission_rod_fresh");
    assert_eq!(s.machine(FRESH, |m| m.input.count(fresh)), 2);
    dress(&mut s);
    assert_eq!(Some(grid(&s)), s.reg.lookup("base:pool_core_grid_t6_lit"));
}

#[test]
fn one_second_of_full_steam_through_the_grand_turbine() {
    for step in [10, 50, 250, 1_000] {
        let mut s = Site::open();
        s.grand(&INLETS, &OUTLETS);
        s.wake(1);
        for d in INLETS {
            s.fill(d, "steam", 8_000);
        }
        s.run(step, 1_000);
        let water = OUTLETS.map(|x| [x, -4, 8]);
        assert_eq!(
            (s.buffered(), s.tanks(&INLETS), s.tanks(&water)),
            (14_400_000, 0, 28_800),
            "步长 {step}"
        );
    }
}

/// 满汽一秒，冷水口共放 `cold` 毫升；返回发出的电、剩下的冷水和烧出的温水。
fn warmed(step: u64, steam: u32, valve: Option<u64>, cold: u32) -> (u64, u32, u32) {
    let mut s = Site::open();
    s.grand(&INLETS, &OUTLETS);
    for (c, w) in COLD.into_iter().zip(WARM) {
        s.put(at(c), "port_fluid_in_t3");
        s.put(at(w), "port_fluid_out_t3");
    }
    s.flush();
    s.wake(1);
    if let Some(ml_s) = valve {
        assert!(s.state.powerplants.set_valve(grand_kit::GRAND, ml_s));
    }
    for d in INLETS {
        s.fill(d, "steam", steam / 4);
    }
    s.fill(COLD[0], "water", cold);
    s.run(step, 1_000);
    (s.buffered(), s.tanks(&COLD), s.tanks(&WARM))
}

#[test]
fn waste_heat_warms_cold_water_without_costing_power() {
    for step in [10, 50, 250, 1_000] {
        let full = warmed(step, 32_000, None, 5_000);
        assert_eq!(full, (14_400_000, 3_400, 1_600), "步长 {step}");
        let half = warmed(step, 16_000, Some(16_000), 5_000);
        assert_eq!(half, (5_400_000, 2_400, 2_600), "步长 {step}");
    }
    // 冷水不够：有多少烧多少，其余的热从冷却塔散掉，电一点不少。
    assert_eq!(warmed(50, 32_000, None, 700), (14_400_000, 0, 700));
}

#[test]
fn the_pool_drives_the_grand_turbine_through_one_pipe() {
    let run = |step: u64| {
        let mut s = Site::open();
        // 蒸汽口、进汽口、冷凝水出口各只装一个，其余口位是外壳。
        s.pool(&STEAM[2..3]);
        s.grand(&INLETS[1..2], &OUTLETS[5..]);
        let pipe = "fluid_pipe_t7";
        for x in [-10, -11] {
            s.put(at([x, 0, 10]), pipe);
        }
        // 冷凝水从机组底下绕过水池背后，到右侧最后一个进水口。
        let mut back: Vec<[i32; 3]> = (8..=22).map(|z| [-23, -5, z]).collect();
        back.extend((-22..=10).map(|x| [x, -5, 22]));
        back.extend((-4..=0).map(|y| [10, y, 22]));
        back.extend((12..=21).rev().map(|z| [10, 0, z]));
        for &d in &back {
            s.put(at(d), pipe);
        }
        s.flush();
        for (from, to) in [([-10, 0, 10], [-11, 0, 10]), (back[0], back[1])] {
            assert!(s.state.conduits.set_arrow(&s.world, at(from), at(to)));
        }
        // 箭头改了要再走一次事件，线路才按新方向重建。
        s.flush();
        s.wake(2);
        s.rods(64 * 9);
        for d in WATER {
            s.fill(d, "water", 14_000);
        }
        // 升到每秒 8,000 毫升要 25 秒，之后管道一直是满的。
        s.run(step, 30_000);
        let before = s.buffered();
        s.run(step, 5_000);
        (s.buffered() - before, s.tanks(&WATER[3..]))
    };
    let (energy, water) = run(50);
    assert_eq!(energy, 3_600 * 1_000 * 5);
    assert!(water > 0, "冷凝水要回得来");
    for step in [10, 250, 1_000] {
        assert_eq!(run(step), (energy, water), "步长 {step}");
    }
}
