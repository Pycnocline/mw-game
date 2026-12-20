//! 冶炼物料口测试共用：摆结构、矿箱、物品管与冷却器。
#![allow(dead_code)]
use crate::common::pump_pos;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_runtime::RawCmd;
use mw_world::{BlockPos, BlockRegistry};

#[allow(non_snake_case)]
pub fn IDLE(g: &mut VoxelGame, dt: f32) {
    g.frame(&Default::default(), dt);
}

pub fn place(g: &mut VoxelGame, p: BlockPos, key: &str) {
    let id = g.registry().lookup(&format!("base:{key}")).unwrap();
    g.set_block(p, id).unwrap();
}

pub fn origin(g: &VoxelGame) -> BlockPos {
    pump_pos(g).offset([1, 4, 0])
}

pub fn command(g: &VoxelGame, op: u64, p: BlockPos, verb: &str, params: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        expected_revision: g.production_revision("base:machine").unwrap(),
        target: "base:machine".into(),
        payload: format!("{verb} {} {} {} {params}", p.x, p.y, p.z).into_bytes(),
    }
}

/// 三节冶炼结构：背面入口口（或外壳）、端盖出料口（或外壳），能量口接电缆与一档发电机。
pub fn smelter(g: &mut VoxelGame, o: BlockPos, ports: bool) {
    let at = |x, y, z| o.offset([x, y, z]);
    place(g, o, "smelter_controller_t1");
    for p in [at(0, 1, 0), at(0, -1, 0)] {
        place(g, p, "shell_t1");
    }
    place(
        g,
        at(0, 0, -1),
        if ports { "port_item_in" } else { "shell_t1" },
    );
    place(g, at(0, 0, 1), "port_energy_t1");
    for k in 1..=3 {
        place(g, at(k, 0, 0), "smelter_chamber");
        for p in [at(k, 1, 0), at(k, -1, 0), at(k, 0, 1), at(k, 0, -1)] {
            place(g, p, "shell_t1");
        }
    }
    place(
        g,
        at(4, 0, 0),
        if ports { "port_item_out" } else { "shell_t1" },
    );
    place(g, at(0, 0, 2), "cable");
    place(g, at(0, 0, 3), "generator");
}

/// 矿箱、两节物品管接入口口；出料口经两节物品管接二档冷却器，冷却器另有电与冷却液罐。
pub fn line(g: &mut VoxelGame, o: BlockPos) {
    let at = |x, y, z| o.offset([x, y, z]);
    place(g, at(0, 0, -3), "chest");
    place(g, at(0, 0, -2), "pipe_t0");
    for x in [5, 6] {
        place(g, at(x, 0, 0), "pipe_t0");
    }
    place(g, at(7, 0, 0), "cooler_t2");
    place(g, at(7, 0, 1), "cable_t2");
    place(g, at(7, 0, 2), "generator_t2");
    place(g, at(8, 0, 0), "fluid_pipe_t0");
    place(g, at(9, 0, 0), "tank");
    g.frame(&Default::default(), 0.);
    assert!(g.set_arrow(at(6, 0, 0), at(7, 0, 0)));
    let coolant = mw_content::chem_fluid_id("coolant").unwrap();
    g.tank_at(at(9, 0, 0))
        .unwrap()
        .write()
        .unwrap()
        .fill(coolant, 1000)
        .unwrap();
    let coal = |g: &mut VoxelGame, p| g.industry().unwrap().add_fuel(p, "coal", 64);
    assert_eq!(coal(g, at(0, 0, 3)), 64);
    assert_eq!(coal(g, at(7, 0, 2)), 64);
}

pub fn stock(g: &mut VoxelGame, o: BlockPos, ore: &[(&str, u32)]) {
    let chest = g.chest_at(o.offset([0, 0, -3])).unwrap();
    for &(key, n) in ore {
        let id = g.items().id(key).unwrap();
        chest.write().unwrap().give(ItemStack::new(id, n));
    }
}

pub fn fire(g: &mut VoxelGame, o: BlockPos, batches: u32) {
    for (op, verb, params) in [
        (2, "furnace_bricks", "1".to_string()),
        (3, "furnace_order", format!("{batches} 1000")),
    ] {
        let cmd = command(g, op, o, verb, &params);
        g.production_command(cmd).unwrap();
    }
}

pub fn count(g: &mut VoxelGame, p: BlockPos, out: bool, key: &str) -> u32 {
    let id = g.items().id(key).unwrap().0;
    g.industry()
        .unwrap()
        .with_machine(p, |m| {
            if out {
                m.output.count(id)
            } else {
                m.input.count(id)
            }
        })
        .unwrap()
}

/// 流体入口口接冷却液：控制器上方的壳换成 `port_fluid_in_t1`，经一节流体管接一只储罐，罐里灌 `ml` 毫升冷却液。
pub fn coolant_feed(g: &mut VoxelGame, o: BlockPos, ml: u32) {
    place(g, o.offset([0, 1, 0]), "port_fluid_in_t1");
    place(g, o.offset([0, 2, 0]), "fluid_pipe_t0");
    place(g, o.offset([0, 3, 0]), "tank");
    g.frame(&Default::default(), 0.);
    add_coolant(g, o, ml);
}

/// 给冷却液储罐再灌 `ml` 毫升。
pub fn add_coolant(g: &mut VoxelGame, o: BlockPos, ml: u32) {
    let coolant = mw_content::chem_fluid_id("coolant").unwrap();
    let tank = g.tank_at(o.offset([0, 3, 0])).unwrap();
    tank.write().unwrap().fill(coolant, ml).unwrap();
}

/// 流体入口口罐里的冷却液毫升数。
pub fn port_coolant(g: &mut VoxelGame, o: BlockPos) -> u32 {
    g.industry()
        .unwrap()
        .with_machine(o.offset([0, 1, 0]), |m| {
            m.tanks_in[0].read().unwrap().amount()
        })
        .unwrap()
}
