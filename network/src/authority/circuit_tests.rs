//! 信号电路接到权威世界：右键与地形写入都会报到，外观写回地形，存读档接得上，
//! 并与直接驱动同一套规则（单机的用法）逐格一致。

use super::circuit::CircuitHost;
use super::state::AuthorityState;
use super::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_circuit::{Cell, Gate, Look, Piece, Pieces, Site, Switch};
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::Arc;

fn names() -> Arc<NameTable> {
    let mut all = vec!["base:air".to_owned()];
    all.extend(Piece::all().map(Piece::name));
    Arc::new(NameTable::from_names(all))
}

fn host(chunk: Chunk) -> AuthorityState {
    let names = names();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    )
}

fn put(st: &mut AuthorityState, parts: &[(Cell, Option<Piece>)]) {
    let table = names();
    let id = |p: Option<Piece>| {
        let name = p.map_or("base:air".to_owned(), Piece::name);
        let at = table.names().iter().position(|n| *n == name).unwrap();
        BlockId(at as u32)
    };
    let edits = parts
        .iter()
        .map(|&([x, y, z], p)| (BlockPos::new(x, y, z), id(p)))
        .collect();
    assert!(st.land_block_edits(edits));
}

fn chunk(st: &AuthorityState) -> Chunk {
    let snap = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
    snap.unwrap().1.chunks[&ChunkPos::new(0, 0, 0)].clone()
}

fn blocks(st: &AuthorityState) -> BTreeMap<Cell, Piece> {
    let table = Pieces::new(names().names().iter().map(String::as_str));
    let cell = |p: mw_world::LocalPos| [p.x, p.y, p.z].map(i32::from);
    chunk(st)
        .iter()
        .filter_map(|(p, id)| Some((cell(p), table.get(id)?)))
        .collect()
}

fn run(st: &mut AuthorityState, ms: u64) {
    let end = st.world.now_ms() + ms;
    while st.world.now_ms() < end {
        st.step_world().unwrap();
        st.step_circuit().unwrap();
    }
}

/// 三个不同周期的自振电路，各带一盏灯，另有拉杆控制的锁存。
fn scene() -> Vec<(Cell, Option<Piece>)> {
    let gate = |g| Piece::Gate(g, Look::Off, 3);
    let lamp = Piece::Lamp(Look::Off);
    let mut out = Vec::new();
    for (i, delay) in [1, 4, 8].into_iter().enumerate() {
        let z = i as i32 * 4;
        out.push(([1, 0, z], gate(Gate::Inverter)));
        out.push(([2, 0, z], gate(Gate::Delay(delay))));
        for (x, dz) in [(3, 0), (3, 1), (2, 1), (1, 1), (0, 1), (0, 0)] {
            out.push(([x, 0, z + dz], Piece::Wire(0)));
        }
        out.push(([4, 0, z], lamp));
    }
    out.push(([0, 5, 0], Piece::Switch(Switch::Lever, false)));
    out.push(([1, 5, 0], gate(Gate::Latch)));
    out.push(([2, 5, 0], lamp));
    out.into_iter().map(|(c, p)| (c, Some(p))).collect()
}

const LEVER_ON: Option<Piece> = Some(Piece::Switch(Switch::Lever, true));

#[test]
fn the_server_matches_the_same_rules_driven_directly() {
    let mut st = host(Chunk::default());
    st.step_circuit().unwrap();
    put(&mut st, &scene());
    let mut local: BTreeMap<Cell, Piece> = BTreeMap::new();
    let mut site = Site::new();
    site.advance(st.world.now_ms(), &[]);
    let edit = |site: &mut Site, local: &mut BTreeMap<Cell, Piece>, c, p: Option<Piece>| {
        local.insert(c, p.unwrap());
        site.edit(c, p);
    };
    for (c, p) in scene() {
        edit(&mut site, &mut local, c, p);
    }
    for round in 0..200 {
        if round == 40 {
            put(&mut st, &[([0, 5, 0], LEVER_ON)]);
            edit(&mut site, &mut local, [0, 5, 0], LEVER_ON);
        }
        run(&mut st, 50);
        for (c, p) in site.advance(st.world.now_ms(), &[]).writes {
            edit(&mut site, &mut local, c, Some(p));
        }
        assert_eq!(blocks(&st), local, "第 {round} 刻");
    }
    assert_eq!(local[&[4, 0, 0]], Piece::Lamp(Look::Busy));
    assert_eq!(local[&[2, 5, 0]], Piece::Lamp(Look::On));
}

#[test]
fn a_restart_keeps_the_latch_and_reconciles_with_newer_blocks() {
    let mut st = host(Chunk::default());
    put(&mut st, &scene());
    run(&mut st, 500);
    put(&mut st, &[([0, 5, 0], LEVER_ON)]);
    run(&mut st, 500);
    let mut store = MemoryStore::default();
    st.circuit.save(&mut store).unwrap();
    // 存档点之后拉杆被拆：地形由日志重放得到，电路域停在存档点。
    put(&mut st, &[([0, 5, 0], None)]);
    let mut again = host(chunk(&st));
    again.circuit = CircuitHost::open(&mut store, names().names()).unwrap();
    run(&mut again, 500);
    assert_eq!(blocks(&again)[&[2, 5, 0]], Piece::Lamp(Look::On));
    assert!(!blocks(&again).contains_key(&[0, 5, 0]));
}
