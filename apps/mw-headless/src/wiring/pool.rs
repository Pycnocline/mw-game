//! 大厂接入宿主线程池后，断线时刻及逐台状态应与串行世界相同。

use super::{machine, pair, ModuleSet, RawCmd, WorldConfig};
use mw_mod_machine::{MachineSnapshot, MACHINE_ID as M};
use mw_mod_power::{BlockPowerModule, PowerReading, BLOCK_POWER_ID as P};
use mw_world::BlockPos;

fn replay(threads: usize) -> u64 {
    let mut set = ModuleSet::new();
    set.add(machine().wired()).add(BlockPowerModule);
    pair(&mut set);
    let mut world = set
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap();
    let submit = |world: &mut mw_runtime::World, op, target: &str, text: &str| {
        world
            .submit(RawCmd {
                target: target.into(),
                player: 1,
                op,
                expected_revision: world.revision(target).unwrap(),
                payload: text.as_bytes().to_vec(),
            })
            .unwrap();
    };
    submit(&mut world, 1, P, "place 0 0 0 base:generator");
    submit(&mut world, 2, P, "fuel 0 0 0 base:coal 1");
    submit(&mut world, 3, P, "place 1 0 0 base:cable");
    // 只有最前一台接电。其余端点孤立，断线后首台也必须停机。
    for i in 0..513 {
        submit(
            &mut world,
            4 + i,
            M,
            &format!("place_machine {} 0 0 1 1 64", 2 + i),
        );
    }
    submit(&mut world, 517, M, "insert 2 0 0 1 2");
    submit(&mut world, 518, M, "order 2 0 0 1 1");
    world.advance(57).unwrap();
    submit(&mut world, 519, P, "remove 1 0 0");
    world.advance(43).unwrap();
    let machines = &world.snapshot::<MachineSnapshot>().unwrap().1.machines;
    assert_eq!(machines.len(), 513);
    assert_eq!(machines[0].progress_ms, Some(57));
    assert_eq!(machines[0].energy_used, 57 * 20);
    let energy = &world.snapshot::<PowerReading>().unwrap().1.energy;
    assert_eq!(energy[&BlockPos::new(0, 0, 0)], 600_000 - 57 * 20);
    world.digest()
}

#[test]
fn two_pages_and_a_mid_tick_disconnect_match_serial() {
    assert_eq!(replay(2), replay(1));
}
