//! 单机与服务端对拍（#1607 验收样例 1）：同一套谐质网络摆法、命令与游戏时间，数量逐位一致。
//! 摆法、命令和期望值与展示世界 `client/showcase/src/magic_net.rs`（单机路径）相同，由规则独立推导。

use super::super::domain_tests::{plan, registry};
use super::super::*;
use crate::authority::pack_wire;
use mw_items::ItemStack;
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};
use std::sync::Arc;

/// 整套摆法平移到一个区块内。
fn at((x, z): (i32, i32)) -> BlockPos {
    BlockPos::new(x + 1, 1, z + 8)
}

const TERMINAL: (i32, i32) = (0, 0);
const CONVERTER: (i32, i32) = (0, 3);
const INTAKE: (i32, i32) = (1, 3);
const SOURCE: (i32, i32) = (0, 6);
const PUMP: (i32, i32) = (1, 6);
const TARGET: (i32, i32) = (5, 6);
const BENCH: (i32, i32) = (0, -3);
const CHEST: (i32, i32) = (1, -3);
const SUPPLY: (i32, i32) = (0, -4);

const BLOCKS: [((i32, i32), &str); 12] = [
    (TERMINAL, "base:essence_terminal"),
    (CONVERTER, "base:essence_converter"),
    (INTAKE, "base:essence_tank"),
    (SOURCE, "base:essence_tank_dense"),
    (PUMP, "base:essence_pump"),
    ((2, 6), "base:essence_pipe"),
    ((3, 6), "base:essence_pipe"),
    ((4, 6), "base:essence_pipe"),
    (TARGET, "base:essence_tank_reinforced"),
    (BENCH, "base:essence_auto_workbench"),
    (CHEST, "base:chest"),
    (SUPPLY, "base:essence_supply_port"),
];

fn xyz(p: (i32, i32)) -> String {
    let p = at(p);
    format!("{} {} {}", p.x, p.y, p.z)
}

#[test]
fn the_server_gets_the_same_amounts_as_single_player() {
    let mut reg = registry();
    let mut chunk = Chunk::filled(AIR);
    for (p, name) in BLOCKS {
        let id = reg
            .lookup(name)
            .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap());
        chunk.set(at(p).local(), id);
    }
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let [stone, coal] = ["stone", "coal"].map(|k| items.id(k).unwrap());
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut server =
        mw_mod_containers::Containers::new(Arc::new(pack_wire::build(&plan()).unwrap().0));
    let chest_at = at(CHEST);
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(stone, 8));
    server.set_slots([chest_at.x, chest_at.y, chest_at.z], slots);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step_chests(&snap, &revs, 0, &mut server).unwrap();

    let link = xyz(TERMINAL);
    let script = [
        (TERMINAL, "insert", "rigid 100".to_owned()),
        (INTAKE, "fill", "rigid 50".to_owned()),
        (CONVERTER, "link", link.clone()),
        (CONVERTER, "set", format!("tank {}", xyz(INTAKE))),
        (SOURCE, "fill", "rigid 200".to_owned()),
        (BENCH, "link", link.clone()),
        (BENCH, "set", format!("chest {}", xyz(CHEST))),
        (BENCH, "set", "need rigid 10".to_owned()),
        (BENCH, "set", "recipe coal 1 stone 2".to_owned()),
        (SUPPLY, "link", link),
        (SUPPLY, "set", format!("bench {}", xyz(BENCH))),
        (BENCH, "set", "batch 1".to_owned()),
    ];
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    for (p, op, args) in script {
        sites
            .command(mw_packs::ESSENCE_NET_ID, op, at(p), &args)
            .unwrap();
    }
    for second in 1..=30 {
        host.step_chests(&snap, &revs, second * 1000, &mut server)
            .unwrap();
    }
    let sites = host.state_mut().sites.as_mut().unwrap();
    let mut amount = |p, op, args| {
        let out = sites
            .command(mw_packs::ESSENCE_NET_ID, op, at(p), args)
            .unwrap();
        u32::from_le_bytes(out.try_into().unwrap())
    };
    assert_eq!(amount(TARGET, "drain", "rigid 500"), 200);
    assert_eq!(amount(SOURCE, "drain", "rigid 500"), 0);
    assert_eq!(amount(TERMINAL, "withdraw", "rigid 600"), 140);
    let chest = server.get([chest_at.x, chest_at.y, chest_at.z]).unwrap();
    assert_eq!(chest.count_of(coal.0), 1);
    assert_eq!(chest.count_of(stone.0), 6);
}
