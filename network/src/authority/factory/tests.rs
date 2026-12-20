//! 工厂线宿主：服务端镜像世界后，机器能放、通电、生产，并随存档域写出。

use super::*;
use crate::authority::pack_wire;
use mw_runtime::PackPlan;
use mw_save::ChunkStore;
use mw_world::{BlockRegistry, Chunk, AIR};

fn plan() -> PackPlan {
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect();
    PackPlan { ordered }
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    let packs = mw_packs::builtin();
    let plan = plan();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    reg
}

fn snapshot(chunk: &Chunk) -> TerrainSnapshot {
    TerrainSnapshot {
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk.clone())]),
    }
}

#[test]
fn placed_machine_is_powered_and_produces_on_server_time() {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let at = |x| BlockPos::new(x, 1, 1);
    let mut chunk = Chunk::filled(AIR);
    let mut revs = BTreeMap::new();
    host.step(&snapshot(&chunk), &revs, 0).unwrap();
    for (x, name) in [
        (0, "base:generator"),
        (1, "base:cable"),
        (2, "base:crusher"),
    ] {
        chunk.set(at(x).local(), reg.lookup(name).unwrap());
    }
    revs.insert([0, 0, 0], 1);
    host.step(&snapshot(&chunk), &revs, 0).unwrap();
    let ind = &mut host.state_mut().industry;
    assert!(ind.is_machine(at(2)));
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    assert!(ind.add_fuel(at(0), "coal", 5) > 0);
    ind.with_machine(at(2), |m| m.input.insert(ore, 4)).unwrap();
    for t in 1..=200u64 {
        host.step(&snapshot(&chunk), &revs, t * 100).unwrap();
    }
    let made = host
        .state_mut()
        .industry
        .with_machine(at(2), |m| m.output.count(dust))
        .unwrap();
    assert_eq!(made, 6, "与单机一致：两批，每批 2 矿出 3 粉");
}

#[test]
fn removing_a_machine_block_reports_returned_goods() {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let pos = BlockPos::new(2, 1, 1);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(pos.local(), reg.lookup("base:crusher").unwrap());
    let mut revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step(&snapshot(&chunk), &revs, 0).unwrap();
    let ore = host
        .state_mut()
        .industry
        .items()
        .id("copper_ore")
        .unwrap()
        .0;
    host.state_mut()
        .industry
        .with_machine(pos, |m| m.input.insert(ore, 3))
        .unwrap();
    chunk.set(pos.local(), AIR);
    revs.insert([0, 0, 0], 2);
    host.step(&snapshot(&chunk), &revs, 0).unwrap();
    assert!(host.lost_drops > 0, "拆机退回的货物要有去处记录");
    assert!(!host.state_mut().industry.is_machine(pos));
}

#[test]
fn machine_inventory_survives_save_and_reopen() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let pos = BlockPos::new(2, 1, 1);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(pos.local(), reg.lookup("base:crusher").unwrap());
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    let ore = {
        let (items, recipes) = pack_wire::build(&plan()).unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let mut host =
            FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 0).expect("factory");
        host.step(&snapshot(&chunk), &revs, 0).unwrap();
        let ore = host
            .state_mut()
            .industry
            .items()
            .id("copper_ore")
            .unwrap()
            .0;
        host.state_mut()
            .industry
            .with_machine(pos, |m| m.input.insert(ore, 3))
            .unwrap();
        store.begin_batch();
        host.save(&mut store).unwrap();
        store.flush().unwrap();
        ore
    };
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 0).expect("factory");
    host.step(&snapshot(&chunk), &revs, 0).unwrap();
    let kept = host
        .state_mut()
        .industry
        .with_machine(pos, |m| m.input.count(ore));
    assert_eq!(kept, Some(3), "重开后机器与库存还在");
}
