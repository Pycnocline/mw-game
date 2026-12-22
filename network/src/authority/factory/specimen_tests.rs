//! 联机放取个体：蜂王和雄蜂在背包与蜂箱、实验室之间搬动，日志重放得到同样的结果。

use super::domain_tests::{plan, registry, POS};
use super::exec_tests::{cmd, send, state_on, ME};
use super::FactoryHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_factory::Kind;
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;

/// 在机器位置放一个 `block`，建好站点后发 `setup` 里的站点命令。
fn station(block: &str, setup: &[(&str, &str)]) -> AuthorityState {
    let mut reg = registry();
    let id = reg
        .lookup(block)
        .unwrap_or_else(|| reg.register(BlockDef::solid(block, 0)).unwrap());
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), id);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    let packs = mw_packs::pack_sites();
    let target = packs
        .sites
        .iter()
        .find(|s| s.block == block)
        .unwrap()
        .target;
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    for (op, args) in setup {
        sites.command(target, op, POS, args).unwrap();
    }
    // 蜂王寿终后蜂箱里才有后代。
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 300_000)
        .unwrap();
    // 权威地形也要是同一个方块：重放时工厂按它核对站点还在不在。
    let mut st = state_on(1, id);
    st.factory = Some(host);
    st
}

fn carried(st: &AuthorityState, key: &str) -> u32 {
    let id = st.players.registry().id(key).unwrap();
    let inv = st.players.core(ME).unwrap().active();
    [&inv.inv, &inv.pack]
        .into_iter()
        .flat_map(|i| i.slots().iter().flatten())
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum()
}

fn press(st: &mut AuthorityState, op: u64, key: &str) -> bool {
    let rev = st.factory.as_ref().unwrap().rev();
    let item = format!("specimen:{key}");
    send(st, op, &cmd(Kind::Configure, &item, 1, rev)).is_ok()
}

fn page(st: &AuthorityState) -> Vec<u8> {
    let at = [POS.x, POS.y, POS.z];
    st.factory
        .as_ref()
        .unwrap()
        .window_data(at)
        .expect("站点页")
}

/// 取出、放回、再取出；然后用同样的初始状态重放日志，背包和页面要一致。
fn round_trip(block: &str, setup: &[(&str, &str)], take: &str, put: &str, item: &str) {
    let dir = tempfile::tempdir().unwrap();
    let mut live = station(block, setup);
    live.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    assert!(!press(&mut live, 1, put), "背包里没有个体时放不进");
    assert!(press(&mut live, 2, take));
    assert_eq!(carried(&live, item), 1);
    let taken = page(&live);
    assert!(press(&mut live, 3, put));
    assert_eq!(carried(&live, item), 0);
    assert_ne!(page(&live), taken, "放回后页面变化");
    assert!(press(&mut live, 4, take));
    assert_eq!(carried(&live, item), 1);
    let want = page(&live);
    drop(live.handoff.take());

    let mut again = station(block, setup);
    again.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    let out = recover(&mut again, 0).unwrap();
    assert_eq!(out.redone, 3);
    assert_eq!(carried(&again, item), 1);
    assert_eq!(page(&again), want);
}

#[test]
fn a_bee_moves_between_the_bag_and_a_hive_and_replays() {
    round_trip(
        "base:apiary_wood",
        &[("queen", "field field")],
        "specimen_take_queen",
        "specimen_queen",
        "bee_queen",
    );
}

#[test]
fn a_bee_moves_between_the_bag_and_the_lab_and_replays() {
    // 基因组从一座蜂箱的后代里取：背包里雄蜂的附加数据就是实验室装样命令要的十六进制。
    let mut hive = station("base:apiary_wood", &[("queen", "field field")]);
    assert!(press(&mut hive, 1, "specimen_take_drone"));
    let reg = hive.players.registry();
    let drone = reg.id("bee_drone").unwrap();
    let inv = hive.players.core(ME).unwrap().active();
    let stack = [&inv.inv, &inv.pack]
        .into_iter()
        .flat_map(|i| i.slots().iter().flatten())
        .find(|s| s.item == drone)
        .unwrap();
    let data = reg.entry(*stack, "individual.genome").expect("带基因组");
    let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
    round_trip(
        mw_packs::LAB_TERMINAL_BLOCK,
        &[("load", &format!("drone {hex}"))],
        "specimen_take",
        "specimen_drone",
        "bee_drone",
    );
}
