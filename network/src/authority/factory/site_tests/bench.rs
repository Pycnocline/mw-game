//! 谐质网络的自动谐工作台在服务端取料出货：料在服务端箱子里，经刷新、办单、写回。
//! 期望值手算：样板 rigid 20 谐（供给口一秒领齐），配方 copper_ore 2 件出 coal 1 件。

use super::super::domain_tests::{plan, registry};
use super::super::*;
use crate::authority::pack_wire;
use mw_items::ItemStack;
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};
use std::sync::Arc;

const TERMINAL: BlockPos = BlockPos::new(0, 1, 1);
const BENCH: BlockPos = BlockPos::new(4, 1, 1);
const CHEST: BlockPos = BlockPos::new(5, 1, 1);
const SUPPLY: BlockPos = BlockPos::new(4, 2, 1);

#[test]
fn a_bench_consumes_server_chest_items_and_stores_the_product_once() {
    let mut reg = registry();
    let blocks = [
        ("base:essence_terminal", TERMINAL),
        ("base:essence_auto_workbench", BENCH),
        ("base:essence_supply_port", SUPPLY),
        ("base:chest", CHEST),
    ]
    .map(|(name, at)| {
        let id = reg
            .lookup(name)
            .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap());
        (id, at)
    });
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let ids = ["copper_ore", "coal"].map(|k| items.id(k).unwrap());
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut server =
        mw_mod_containers::Containers::new(Arc::new(pack_wire::build(&plan()).unwrap().0));
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(ids[0], 5));
    server.set_slots([CHEST.x, CHEST.y, CHEST.z], slots);
    let mut chunk = Chunk::filled(AIR);
    for (id, at) in blocks {
        chunk.set(at.local(), id);
    }
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step_chests(&snap, &revs, 0, &mut server).unwrap();
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    for (op, at, args) in [
        ("insert", TERMINAL, "rigid 100"),
        ("link", BENCH, "0 1 1"),
        ("link", SUPPLY, "0 1 1"),
        ("set", SUPPLY, "bench 4 1 1"),
        ("set", BENCH, "chest 5 1 1"),
        ("set", BENCH, "need rigid 20"),
        ("set", BENCH, "recipe coal 1 copper_ore 2"),
        ("set", BENCH, "batch 1"),
    ] {
        sites
            .command(mw_packs::ESSENCE_NET_ID, op, at, args)
            .unwrap();
    }
    for second in 1..=10 {
        host.step_chests(&snap, &revs, second * 1000, &mut server)
            .unwrap();
    }
    let chest = server.get([CHEST.x, CHEST.y, CHEST.z]).unwrap();
    assert_eq!(chest.count_of(ids[0].0), 3);
    assert_eq!(chest.count_of(ids[1].0), 1);
}
