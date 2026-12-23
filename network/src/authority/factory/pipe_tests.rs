//! 管件设置窗口：服务端按坐标回显现有设置，设置命令经工厂域提交后窗口随之变化。

use super::domain_tests::{plan, registry, POS};
use super::*;
use crate::authority::pack_wire;
use mw_factory_host::PipeWindow;
use mw_mod_factory::{apply_in, check_in, list_item, FactoryOp, FactoryStage, Intent, Kind};
use mw_world::{BlockRegistry, Chunk, AIR};

fn host_with_sorter() -> FactoryHost {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), reg.lookup("base:pipe_sorter").unwrap());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    host
}

fn lines(host: &FactoryHost, pos: [i32; 3]) -> Option<Vec<String>> {
    let bytes = host.window_data(pos)?;
    assert!(PipeWindow::is_pipe(&bytes));
    Some(PipeWindow::decode(&bytes).unwrap().lines)
}

#[test]
fn a_pipe_cell_answers_with_its_settings_and_other_cells_with_nothing() {
    let mut host = host_with_sorter();
    let at = [POS.x, POS.y, POS.z];
    assert_eq!(lines(&host, at), Some(vec!["filter:".to_owned()]));
    assert_eq!(host.window_data([9, 9, 9]), None);
    let intent = Intent {
        expect_rev: None,
        op: FactoryOp {
            kind: Kind::Configure,
            pos: at,
            item: list_item(1, &["copper_ore"]),
            n: 1,
        },
    };
    let checked = check_in(&host.view(), &intent).unwrap();
    let mut stage = FactoryStage::default();
    apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
    host.commit(&stage).unwrap();
    assert_eq!(host.rev(), 1);
    assert_eq!(
        lines(&host, at),
        Some(vec!["filter:".to_owned(), "list:1:copper_ore".to_owned()])
    );
    // 不认识的物品整条拒绝，修订不变。
    let bad = Intent {
        op: FactoryOp {
            item: list_item(0, &["no_such_item"]),
            ..intent.op
        },
        ..intent
    };
    assert!(check_in(&host.view(), &bad).is_err());
    assert_eq!(host.rev(), 1);
}

#[test]
fn the_pipe_window_round_trips_and_rejects_damaged_bytes() {
    let win = PipeWindow {
        rev: 9,
        lines: vec!["filter:coal".into(), "list:2:stick,coal".into()],
    };
    let bytes = win.encode();
    assert_eq!(PipeWindow::decode(&bytes).unwrap(), win);
    assert!(PipeWindow::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut more = bytes.clone();
    more.push(0);
    assert!(PipeWindow::decode(&more).is_err());
    assert!(PipeWindow::decode(&[2, 0]).is_err());
}

#[test]
fn cover_settings_ride_in_front_of_any_window() {
    // 按线格式手写：标记、4 字节长度、管件窗口、原内容。
    let head = PipeWindow {
        rev: 9,
        lines: vec!["cover:2:switch:5".to_owned()],
    }
    .encode();
    let mut bytes = b"\xffCVR".to_vec();
    bytes.extend((head.len() as u32).to_le_bytes());
    bytes.extend(&head);
    bytes.extend([7, 8]);
    let (lines, inner) = PipeWindow::split_covers(&bytes).unwrap();
    assert_eq!(lines, ["cover:2:switch:5"]);
    assert_eq!(inner, [7, 8]);
    assert!(PipeWindow::split_covers(&bytes[..12]).is_err());
    assert_eq!(
        PipeWindow::split_covers(&[7, 8]).unwrap(),
        (Vec::new(), &[7u8, 8][..])
    );
}

#[test]
fn an_arrow_is_set_and_cleared_on_pipes_only() {
    let reg = registry();
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), reg.lookup("base:pipe_t0").unwrap());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    let set = |host: &mut FactoryHost, pos: [i32; 3], item: &str| {
        let intent = Intent {
            expect_rev: None,
            op: FactoryOp {
                kind: Kind::Configure,
                pos,
                item: item.to_owned(),
                n: 1,
            },
        };
        let checked = check_in(&host.view(), &intent).map_err(drop)?;
        let mut stage = FactoryStage::default();
        apply_in(&host.view(), &mut stage, &checked.plan).map_err(drop)?;
        host.commit(&stage).map(drop).map_err(drop)
    };
    let at = [POS.x, POS.y, POS.z];
    set(&mut host, at, "arrow:0").unwrap();
    assert_eq!(
        host.state.conduits.arrows().get(POS),
        Some(POS.offset([1, 0, 0]))
    );
    set(&mut host, at, "arrow:none").unwrap();
    assert_eq!(host.state.conduits.arrows().get(POS), None);
    assert!(set(&mut host, at, "arrow:9").is_err());
    assert!(set(&mut host, [9, 9, 9], "arrow:0").is_err());
}
