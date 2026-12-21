//! 站点宿主在服务端的装配：基因实验室终端放下即建站，命令生效，拆除后站点退出。

use super::domain_tests::{plan, registry};
use super::*;
use crate::authority::pack_wire;
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};

const TERMINAL: BlockPos = BlockPos::new(3, 1, 1);

fn host_with_terminal(placed: bool) -> (FactoryHost, mw_world::BlockId) {
    let mut reg = registry();
    let block = reg.lookup(mw_packs::LAB_TERMINAL_BLOCK).unwrap_or_else(|| {
        reg.register(BlockDef::solid(mw_packs::LAB_TERMINAL_BLOCK, 0))
            .unwrap()
    });
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    if placed {
        chunk.set(TERMINAL.local(), block);
    }
    let snap = TerrainSnapshot {
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    (host, block)
}

#[test]
fn terminal_placement_creates_a_station_that_takes_commands() {
    let (mut host, _) = host_with_terminal(true);
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    let target = mw_packs::pack_sites().sites[0].target;
    // 站点存在：入库 40 单位水成功。没有站点时命令会被拒绝。
    sites
        .command(target, "stock", TERMINAL, "water 40")
        .unwrap();
}

#[test]
fn without_a_terminal_commands_are_rejected() {
    let (mut host, _) = host_with_terminal(false);
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    let target = mw_packs::pack_sites().sites[0].target;
    assert!(sites
        .command(target, "stock", TERMINAL, "water 40")
        .is_err());
}
