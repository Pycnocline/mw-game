//! 充谐台在服务端工厂宿主里：放下即建站，能供料、能取走。

use super::super::domain_tests::{plan, registry};
use super::super::{BlockPos, ChunkPos, FactoryHost};
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_world::{BlockDef, Chunk, AIR};
use std::collections::BTreeMap;

const AT: BlockPos = BlockPos::new(3, 1, 1);

/// 充谐台：放下即建站，走一秒后能供料，取走的量要够。
#[test]
fn a_charger_takes_essence_and_gives_it_to_a_wand() {
    let mut reg = registry();
    let block = reg
        .register(BlockDef::solid(mw_packs::CHARGER_BLOCK, 0))
        .unwrap();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(AT.local(), block);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step(&snap, &revs, 0).unwrap();
    host.step(&snap, &revs, 1_000).unwrap();
    let at = [AT.x, AT.y, AT.z];
    assert_eq!(host.charger_stock(at), Some([0; 4]));
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    // 这一秒要的是第二种（流）。
    sites
        .command(mw_packs::CHARGER_ID, "fill", AT, "flow 10")
        .unwrap();
    assert!(host.take_charge(at, [0, 11, 0, 0]).is_err());
    host.take_charge(at, [0, 4, 0, 0]).unwrap();
    assert_eq!(host.charger_stock(at), Some([0, 6, 0, 0]));
    assert_eq!(
        mw_packs::describe_site(host_sim(&mut host), at)
            .unwrap()
            .kind,
        "charger"
    );
}

fn host_sim(host: &mut FactoryHost) -> &mw_runtime::World {
    host.state_mut().sites.as_ref().expect("站点宿主").sim()
}
