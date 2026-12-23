//! 流体管卸载与未载全离开回归测试（#2315）。

mod unload_rig;

use mw_runtime::MemoryStore;
use mw_world::{BlockRegistry, WorldEvent, AIR};
use unload_rig::*;

fn fluid_readings(r: &Rig) -> (u32, u64, u64) {
    let steam_in = r.machine_in_ml(at(18, 1));
    let fuel = r.ind.generator_status(at(18, 1)).unwrap().fuel;
    let stored = r.ind.storage_status(at(20, 1)).unwrap().stored;
    (steam_in, fuel, stored)
}

/// 储罐(13) -> 跨区块流体管(14..=17) -> 蒸汽机(18) -> 电缆(19) -> 蓄电池(20)。
fn fluid_rig() -> Rig {
    let mut r = Rig::new(&[C0, C1]);
    assert_eq!(r.ind.fluid_key(STEAM), Some("steam"));
    r.place(at(13, 1), "base:tank");
    for x in 14..=17 {
        r.place(at(x, 1), "base:fluid_pipe_t0");
    }
    r.place(at(18, 1), "base:steam_engine_t0");
    r.place(at(19, 1), "base:cable_t0");
    r.place(at(20, 1), "base:battery");
    r.settle();
    let tank = r.cont.tanks().tank_at(&r.world, at(13, 1)).unwrap();
    assert_eq!(tank.write().unwrap().fill(STEAM, 8_000).unwrap(), 8_000);
    r.settle();
    r
}

#[test]
fn fluid_pipe_matches_before_and_after_full_load_on_revisit() {
    let run_case = |wait_full: bool| {
        let mut r = fluid_rig();
        assert_eq!(r.ind.fluid_pipes().run_count(), 1);
        r.run(2, 100);
        let c0 = r.world.remove_chunk(C0).unwrap();
        let c1 = r.world.remove_chunk(C1).unwrap();
        r.settle();
        // 只载入源端所在区块，未载全。
        r.world.insert_chunk(C0, c0);
        r.settle();
        if wait_full {
            r.world.insert_chunk(C1, c1);
            r.settle();
            r.world.remove_chunk(C1).unwrap();
        }
        r.world.remove_chunk(C0).unwrap();
        r.settle();
        r.poke_far_chunk();
        assert_eq!(r.ind.fluid_pipes().run_count(), 1, "wait_full={wait_full}");
        r.run(60, 100);
        fluid_readings(&r)
    };
    let partial = run_case(false);
    let full = run_case(true);
    assert_eq!(partial, full);
    assert!(
        full.0 > 0 && full.1 > 0,
        "蒸汽罐与发电缓冲必须持续进货：{full:?}"
    );
}

#[test]
fn fluid_pipe_matches_from_save_before_and_after_full_load() {
    let run_case = |wait_full: bool| {
        let mut orig = fluid_rig();
        orig.run(2, 100);
        let mut store = MemoryStore::default();
        assert!(orig.ind.save_state(&mut store).is_empty());
        orig.ind.save_transit(&mut store).unwrap();
        assert!(orig.cont.save_state(&mut store).is_empty());
        let saved_c0 = orig.world.remove_chunk(C0).unwrap();
        let saved_c1 = orig.world.remove_chunk(C1).unwrap();
        // 重建只含已驻留机器与储罐的新会话，模拟读档后尚未载全区块。
        let mut r = Rig::new(&[]);
        assert!(r.ind.load_state(&mut store).is_empty());
        r.ind.load_transit(&mut store).unwrap();
        assert!(r.cont.load_state(&mut store).is_empty());
        let resident: Vec<WorldEvent> = [
            (at(18, 1), "base:steam_engine_t0"),
            (at(19, 1), "base:cable_t0"),
            (at(20, 1), "base:battery"),
        ]
        .into_iter()
        .map(|(pos, name)| WorldEvent::BlockChanged {
            pos,
            old: AIR,
            new: r.reg.lookup(name).unwrap(),
        })
        .collect();
        r.ind.apply(&r.world, &resident);
        // 只载入源端区块 C0，还没载入 C1。
        r.world.insert_chunk(C0, saved_c0);
        r.settle();
        if wait_full {
            r.world.insert_chunk(C1, saved_c1);
            r.settle();
            r.world.remove_chunk(C1).unwrap();
        }
        r.world.remove_chunk(C0).unwrap();
        r.settle();
        r.poke_far_chunk();
        assert_eq!(r.ind.fluid_pipes().run_count(), 1, "wait_full={wait_full}");
        r.run(60, 100);
        fluid_readings(&r)
    };
    let partial = run_case(false);
    let full = run_case(true);
    assert_eq!(partial, full);
    assert!(
        full.0 > 0 && full.1 > 0,
        "读档后未载全离开也必须持续进汽发电：{full:?}"
    );
}

#[test]
fn fluid_pipe_break_on_loaded_half_retires_and_conserves_fluid() {
    let mut r = fluid_rig();
    r.run(2, 100);
    r.world.remove_chunk(C1).unwrap();
    r.settle();
    assert_eq!(r.ind.fluid_pipes().run_count(), 1);
    r.world.set_block(at(14, 1), AIR);
    let (_, dropped) = r.settle();
    assert_eq!(r.ind.fluid_pipes().run_count(), 0);
    assert_eq!(r.ind.fluid_pipes().in_transit(), 0);
    let total_tank = r.tank_ml(at(13, 1)) + dropped + r.machine_in_ml(at(18, 1));
    assert!(total_tank > 0 && total_tank <= 8_000, "守恒：{total_tank}");
}

#[test]
fn unloaded_fluid_pipe_depends_only_on_game_time() {
    let run_with = |step_ms: u64| {
        let mut r = fluid_rig();
        r.world.remove_chunk(C0).unwrap();
        r.world.remove_chunk(C1).unwrap();
        r.settle();
        r.poke_far_chunk();
        r.run(30, step_ms);
        (r.ind.fluid_pipes().in_transit(), fluid_readings(&r))
    };
    assert_eq!(run_with(50), run_with(100));
    assert_eq!(run_with(100), run_with(1_000));
}
