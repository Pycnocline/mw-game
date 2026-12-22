//! 服务端的导入导出口：按游戏时间搬物品和液体，联机右键指定。
use super::*;

const IN: [i32; 3] = [2, 2, 1];
const OUT: [i32; 3] = [3, 2, 1];
const SOURCE: [i32; 3] = [2, 3, 1];
const TARGET: [i32; 3] = [3, 3, 1];
/// 两个口背后的箱子。
const FROM: [i32; 3] = [2, 2, 2];
const INTO: [i32; 3] = [3, 2, 2];
/// 口要挨着线缆才接得上网。
const TERMINAL: [i32; 3] = [4, 1, 1];

#[test]
fn server_ports_move_cargo_and_take_commands() {
    let plan = plan();
    let packs = mw_packs::builtin();
    let mut reg = Registry::new();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    let (items, _) = pack_wire::build(&plan).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();

    let at = |p: [i32; 3]| BlockPos::new(p[0], p[1], p[2]);
    let rack = [1, 1, 1];
    let blocks = [
        (rack, "base:vault_rack"),
        ([2, 1, 1], "base:vault_line_light"),
        (TERMINAL, "base:vault_term"),
        ([3, 1, 1], "base:vault_line_light"),
        (IN, "base:vault_port_in"),
        (OUT, "base:vault_port_out"),
        (SOURCE, "base:tank"),
        (TARGET, "base:tank"),
        (FROM, "base:chest"),
        (INTO, "base:chest"),
    ];
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
    let mut chunk = Chunk::filled(mw_world::AIR);
    for (p, name) in blocks {
        let block = reg.lookup(name).unwrap();
        world.set_block(at(p), block);
        chunk.set(at(p).local(), block);
    }
    let mut before = VaultNet::new(&reg);
    let events = world.drain_events();
    before.apply(&world, &events, &events);
    let disk = mw_vault_host::disk_for("vault_disk_fluid_1").unwrap();
    let stack = disk_stack(&items, &disk).unwrap();
    assert_eq!(
        before.use_rack(at(rack), Some(stack), &items),
        RackUse::Inserted
    );
    let disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
    let stack = disk_stack(&items, &disk).unwrap();
    assert_eq!(
        before.use_rack(at(rack), Some(stack), &items),
        RackUse::Inserted
    );
    assert!(before.save_state(&mut store, &items).is_empty());

    let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
        .unwrap()
        .expect("factory");
    let snap = crate::authority::terrain::TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: [(ChunkPos::new(0, 0, 0), chunk)].into(),
    };
    let revs = [([0, 0, 0], 1)].into();
    let mut now = 0;
    // 库网跟着带箱子的推进走。
    let mut chests =
        mw_mod_containers::Containers::new(Arc::new(pack_wire::build(&plan).unwrap().0));
    let plank = chests.items().id("plank").unwrap();
    let mut planks = vec![None; 27];
    planks[0] = Some(mw_items::ItemStack::new(plank, 8));
    chests.set_slots(FROM, planks);
    chests.set_slots(INTO, vec![None; 27]);
    let count = |chests: &mw_mod_containers::Containers, p| {
        let slots = chests.get(p).unwrap().slots();
        slots.iter().flatten().map(|s| s.count).sum::<u32>()
    };
    let mut step = |host: &mut FactoryHost, chests: &mut mw_mod_containers::Containers, beats| {
        for _ in 0..beats {
            now += 500;
            host.step_chests(&snap, &revs, now, chests).unwrap();
        }
    };
    step(&mut host, &mut chests, 1);
    // 任取一个工厂里登记过名字的液体。
    let fluid = (0..256).find(|&k| host.state.industry.fluid_key(k).is_some());
    let fluid = fluid.expect("登记过的液体");
    let tank = |host: &mut FactoryHost, p| host.state.tanks.tank_at(&host.mirror, at(p)).unwrap();
    let source = tank(&mut host, SOURCE);
    source.write().unwrap().fill(fluid, 2_000).unwrap();
    step(&mut host, &mut chests, 4);
    assert_eq!(source.read().unwrap().contents(), None);
    let view = host.vault_view(TERMINAL, None).expect("terminal online");
    assert!(view.lines.iter().any(|l| l.fluid && l.count == 2_000));

    assert_eq!(count(&chests, FROM), 0);
    assert!(view.lines.iter().any(|l| !l.fluid && l.count == 8));
    let port = |host: &mut FactoryHost| match host.vault_view(OUT, None).expect("port").page {
        Some(RemotePage::Port { fluid, item }) => (fluid, item),
        other => panic!("{other:?}"),
    };
    assert_eq!(port(&mut host), Default::default());
    let next = VaultOp::Gear(GearOp::PortFluid);
    assert_eq!(VaultOp::decode(&next.encode()).unwrap(), next);
    assert!(host.vault_apply(OUT, &next));
    let shown = port(&mut host);
    assert!(!shown.0.is_empty());
    let view = host.vault_view(OUT, None).unwrap();
    assert_eq!(TerminalView::decode(&view.encode()), Ok(view));
    let target = tank(&mut host, TARGET);
    step(&mut host, &mut chests, 4);
    assert_eq!(target.read().unwrap().contents(), Some((fluid, 2_000)));
    // 拿着木板点导出口：指定它，下一拍往箱子里送。
    let pick = VaultOp::Gear(GearOp::PortItem {
        item: "plank".into(),
    });
    assert_eq!(VaultOp::decode(&pick.encode()).unwrap(), pick);
    assert!(host.vault_apply(OUT, &pick));
    assert_eq!(port(&mut host).1, "plank");
    step(&mut host, &mut chests, 4);
    assert_eq!(count(&chests, INTO), 8);
}
