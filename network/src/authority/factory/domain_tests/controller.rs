//! 控制器在服务端搬运：箱子内容每步中途从服务端刷新，搬运不能被盖掉或重复。

use super::super::FactoryHost;
use super::{plan, registry, POS};
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_containers::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const CABLE: BlockPos = BlockPos::new(POS.x + 1, POS.y, POS.z);
const SOURCE: BlockPos = BlockPos::new(POS.x, POS.y, POS.z + 1);
const TARGET: BlockPos = BlockPos::new(POS.x + 2, POS.y, POS.z);

fn snapshot() -> TerrainSnapshot {
    let reg = registry();
    let mut chunk = Chunk::filled(AIR);
    for (name, at) in [
        ("base:controller", POS),
        ("base:control_cable", CABLE),
        ("base:chest", SOURCE),
        ("base:chest", TARGET),
    ] {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

#[test]
fn moving_between_server_chests_keeps_every_item_exactly_once() {
    let plan = plan();
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let coal = items.id("coal").unwrap();
    let mut server = Containers::new(Arc::new(pack_wire::build(&plan).unwrap().0));
    let mut full = vec![None; 27];
    full[0] = Some(mw_items::ItemStack::new(coal, 20));
    server.set_slots([SOURCE.x, SOURCE.y, SOURCE.z], full);
    server.set_slots([TARGET.x, TARGET.y, TARGET.z], vec![None; 27]);
    let mut host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory");
    let (terrain, revs) = (snapshot(), BTreeMap::from([([0, 0, 0], 1)]));
    host.step_chests(&terrain, &revs, 0, &mut server).unwrap();
    for spec in [
        "ctl:program:every(1, function()\n  move(\"a\", \"b\", { batch = 5 })\nend)\n".to_owned(),
        format!("ctl:name:{},{},{}:a", SOURCE.x, SOURCE.y, SOURCE.z),
        format!("ctl:name:{},{},{}:b", TARGET.x, TARGET.y, TARGET.z),
    ] {
        host.state.industry.configure(POS, &spec).unwrap();
    }
    let count = |server: &Containers, p: BlockPos| {
        server
            .get([p.x, p.y, p.z])
            .map_or(0, |c| c.count_of(coal.0))
    };
    for now in (100..=6_000).step_by(100) {
        host.step_chests(&terrain, &revs, now, &mut server).unwrap();
        let total = count(&server, SOURCE) + count(&server, TARGET);
        assert_eq!(total, 20, "{now} 毫秒");
    }
    assert_eq!((count(&server, SOURCE), count(&server, TARGET)), (0, 20));
}
