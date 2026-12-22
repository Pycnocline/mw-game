//! 工厂线宿主：服务端镜像世界后，机器能放、通电、生产，并随存档域写出。

use super::*;
use crate::authority::pack_wire;
use mw_runtime::PackPlan;
use mw_save::ChunkStore;
use mw_save::DirStore;
use mw_world::Registry;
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
        log: Default::default(),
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
    let (_, key, count) = host.next_drop().expect("拆机退回的货物排队等落地");
    assert_eq!((key.as_str(), count), ("copper_ore", 3));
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

#[test]
fn smelter_batch_on_server_time_leaves_hot_ingots_and_slag_like_the_single_player_line() {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    // 三节炉膛、背面入口口、端盖出料口，顶上是外壳（没有流体口，不要求冷却液）；能量口接电缆与发电机。
    let o = BlockPos::new(2, 4, 8);
    let mut chunk = Chunk::filled(AIR);
    let mut put = |d: [i32; 3], name: &str| {
        chunk.set(
            o.offset(d).local(),
            reg.lookup(&format!("base:{name}")).unwrap(),
        );
    };
    put([0, 0, 0], "smelter_controller_t1");
    put([0, 1, 0], "shell_t1");
    put([0, -1, 0], "shell_t1");
    put([0, 0, -1], "port_item_in");
    put([0, 0, 1], "port_energy_t1");
    for k in 1..=3 {
        put([k, 0, 0], "smelter_chamber");
        for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
            put(d, "shell_t1");
        }
    }
    put([4, 0, 0], "port_item_out");
    put([0, 0, 2], "cable");
    put([0, 0, 3], "generator");
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step(&snapshot(&chunk), &revs, 0).unwrap();
    let state = host.state_mut();
    assert_eq!(state.industry.add_fuel(o.offset([0, 0, 3]), "coal", 64), 64);
    let id = |k: &str| state.industry.items().id(k).unwrap().0;
    let (ore, coal) = (id("iron_ore"), id("coal"));
    let at_in = o.offset([0, 0, -1]);
    // 入口口只收映射矿：煤被拒收，铁矿收下 3 块。
    assert_eq!(
        state
            .industry
            .with_machine(at_in, |m| m.input.insert(coal, 3)),
        Some(0)
    );
    assert_eq!(
        state
            .industry
            .with_machine(at_in, |m| m.input.insert(ore, 3)),
        Some(3)
    );
    let now = state.industry.now_ms();
    for line in ["furnace_bricks 2 4 8 1", "furnace_order 2 4 8 1 1000"] {
        state.thermal.command(now, line.as_bytes()).unwrap();
    }
    // 升温 10 秒加一批 4 秒，30 秒足够。
    for t in 1..=300u64 {
        host.step(&snapshot(&chunk), &revs, t * 100).unwrap();
    }
    let state = host.state_mut();
    let id = |k: &str| state.industry.items().id(k).unwrap().0;
    let (hot, slag) = (id("hot_iron_ingot"), id("slag"));
    let out = o.offset([4, 0, 0]);
    let made = state
        .industry
        .with_machine(out, |m| (m.output.count(hot), m.output.count(slag)));
    assert_eq!(made, Some((2, 1)), "3 矿出 2 热锭加 1 炉渣，与单机一致");
    assert_eq!(state.thermal.snapshot().0[0].delivered, 1);
}

#[test]
fn returned_goods_land_as_drops_one_pile_per_tick() {
    use crate::authority::state::AuthorityState;
    use mw_mod_drops::{DropsModule, DropsSnapshot, DROPS_ID};
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_world::NameTable;
    use std::sync::Arc;

    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let names = Arc::new(NameTable::from_names(
        ["air", "stone"].map(|n| format!("base:{n}")).into(),
    ));
    let item_names = Arc::new(NameTable::from_names(
        ["base:copper_ore", "base:iron_ore"]
            .map(String::from)
            .into(),
    ));
    let mut set = ModuleSet::new();
    set.add(super::super::terrain::TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), Chunk::filled(AIR))].into(),
    ));
    set.add(DropsModule);
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names,
        item_names,
        Default::default(),
        Default::default(),
    );
    st.factory = Some(host);
    st.factory
        .as_mut()
        .unwrap()
        .pending
        .push_back(([1, 2, 3], "copper_ore".into(), 70));
    for _ in 0..4 {
        st.step_factory().unwrap();
        st.world.advance(50).unwrap();
    }
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(
        snap.total_spawned, 70,
        "70 件分两堆（64 + 6）落地，一件不少"
    );
    assert_eq!(snap.drop_count, 2);
    assert!(st.factory.as_mut().unwrap().next_drop().is_none());
}
