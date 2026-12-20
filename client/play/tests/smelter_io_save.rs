#![cfg(feature = "factory")]
//! 冶炼物料状态的存档：在制批次随存档恢复，旧布局（没有物料口）读档后照旧计批。
mod smelter_io_kit;
use mw_play::VoxelGame;
use mw_world::BlockPos;
use smelter_io_kit::*;
#[allow(dead_code)]
mod common;
use common::{cfg, run};

fn smelting_save(ports: bool, name: &str) -> (std::path::PathBuf, BlockPos, u32) {
    let path = std::env::temp_dir().join(format!("mw-smelter-io-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, ports);
    line(&mut g, o);
    stock(&mut g, o, &[("iron_ore", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 1);
    // 12 秒：10 秒升温加管程内，批已开工、在制。
    for _ in 0..48 {
        IDLE(&mut g, 0.25);
    }
    let f = g.production_snapshot().furnaces[0].clone();
    g.save().unwrap();
    drop(g);
    (path, o, f.loaded as u32 + f.running as u32 * 10)
}

fn reopen(path: &std::path::Path, o: BlockPos) -> VoxelGame {
    let mut g = VoxelGame::open(Some(path.to_path_buf()), 7, cfg()).unwrap();
    for _ in 0..2000 {
        IDLE(&mut g, 0.);
        let ends = [
            [0, 0, 3],
            [4, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [2, 0, -1],
            [7, 0, 0],
        ];
        if g.block(o).is_some() && ends.iter().all(|d| g.block(o.offset(*d)).is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    IDLE(&mut g, 0.);
    g
}

#[test]
fn in_process_batches_survive_a_save_and_finish_into_the_output_port() {
    let (path, o, seen) = smelting_save(true, "new");
    // 在制 1 批、运行 1 个工位：1 + 10。
    assert_eq!(seen, 11);
    let mut g = reopen(&path, o);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.loaded, f.running, f.delivered), (1, 1, 0));
    let _ = g
        .industry()
        .unwrap()
        .add_fuel(o.offset([0, 0, 3]), "coal", 64);
    for _ in 0..80 {
        IDLE(&mut g, 0.25);
    }
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 1);
    // 管把热锭送进冷却器（5 秒冷却一块、冷却液已在罐里）：出料口、管、冷却器输入与输出合计 2 块。
    let (out, cooler) = (o.offset([4, 0, 0]), o.offset([7, 0, 0]));
    let hot = count(&mut g, out, true, "hot_iron_ingot")
        + count(&mut g, cooler, false, "hot_iron_ingot")
        + g.industry().unwrap().pipes().in_transit() as u32;
    let cooled = count(&mut g, cooler, true, "iron_ingot");
    assert_eq!(hot + cooled, 2);
    let _ = std::fs::remove_dir_all(&path);
}

#[test]
fn an_old_layout_without_item_ports_reloads_and_keeps_counting_batches() {
    // 旧布局：背面与端盖是外壳，没有物料口；旧存档没有物料状态域。
    let (path, o, _) = smelting_save(false, "old");
    // 旧布局存档（没有物料口、没有在制货物）照旧读入。旧版本不写物料状态域的读法由 mw-mod-machine 的测试覆盖。
    let mut g = reopen(&path, o);
    let before = g.production_snapshot().furnaces[0].clone();
    assert_eq!(g.production_snapshot().structures.formed, 1);
    assert_eq!((before.loaded, before.queued), (0, 0));
    assert_eq!(before.temp_deg, 1000);
    let _ = g
        .industry()
        .unwrap()
        .add_fuel(o.offset([0, 0, 3]), "coal", 64);
    for _ in 0..40 {
        IDLE(&mut g, 0.25);
    }
    // 没有口：照旧只计批数，不收发物品。
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 1);
    let _ = std::fs::remove_dir_all(&path);
}
