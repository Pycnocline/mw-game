//! 打标器命令：经工厂域提交后整张相连的管网带上标签，下发数据跟着变。

use super::domain_tests::{registry, POS};
use super::*;
use crate::authority::pack_wire;
use mw_factory_host::{label_item, TagLook};
use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
use mw_world::{BlockRegistry, Chunk, AIR};

#[test]
fn a_label_command_tags_the_whole_connected_network() {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&super::domain_tests::plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    let pipe = reg.lookup("base:pipe").expect("pipe");
    let next = [POS.x + 1, POS.y, POS.z];
    chunk.set(POS.local(), pipe);
    chunk.set(POS.offset([1, 0, 0]).local(), pipe);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    let at = [POS.x, POS.y, POS.z];
    assert_eq!(host.label_marks(at).free, 1);
    let look = TagLook {
        name: "进料".into(),
        icon: None,
        color: Some(2),
    };
    let intent = Intent {
        expect_rev: None,
        op: FactoryOp {
            kind: Kind::Configure,
            pos: at,
            item: label_item(1, &look),
            n: 1,
        },
    };
    let checked = check_in(&host.view(), &intent).unwrap();
    let mut stage = FactoryStage::default();
    apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
    host.commit(&stage).unwrap();
    let marks = host.label_marks(at);
    assert_eq!(marks.cells, vec![(at, 1), (next, 1)]);
    assert_eq!(marks.looks, vec![(1, look.clone())]);
    assert_eq!(marks.free, 2);
    // 不是管线的格子收不了。
    let elsewhere = Intent {
        op: FactoryOp {
            pos: [POS.x, POS.y + 1, POS.z],
            ..intent.op.clone()
        },
        ..intent
    };
    assert!(check_in(&host.view(), &elsewhere).is_err());
}
