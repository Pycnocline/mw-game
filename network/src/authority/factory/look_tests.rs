//! 设备外观由服务端写进地形：成形的裂变堆芯控制器换成待机外观，拆掉一格外壳后换回本名。
//! 预期手算：蓝图成形后站点登记一台设备，控制器该是 `_ready`；外壳少一格不成形，控制器回到本名。

use super::domain_tests::{plan, registry};
use super::*;
use crate::authority::pack_wire;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TERRAIN_ID;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::Registry;
use mw_world::{BlockId, BlockRegistry, Chunk, NameTable, AIR};
use std::sync::Arc;

const O: BlockPos = BlockPos::new(8, 6, 4);

fn shell(reg: &Registry) -> Chunk {
    let id = |n: &str| reg.lookup(&format!("base:{n}")).unwrap();
    let mut chunk = Chunk::filled(AIR);
    let mut put = |d: [i32; 3], b: BlockId| chunk.set(O.offset(d).local(), b);
    for x in -3i32..=3 {
        for y in -1..=1 {
            for z in 0..=6 {
                let ring = x.abs() == 3 || z == 0 || z == 6;
                if (y == -1 || ring)
                    && [x, y, z] != [0, 0, 0]
                    && !(x.abs() == 3 && y == 0 && z == 3)
                {
                    put([x, y, z], id("fission_core_casing_t3"));
                }
            }
        }
    }
    for x in [-3, 3] {
        for z in [0, 6] {
            put([x, 2, z], id("fission_core_casing_t3"));
        }
    }
    put([0, 0, 0], id("fission_core_controller_t3"));
    put([3, 0, 3], id("port_energy_t3"));
    put([-3, 0, 3], id("port_energy_t3"));
    chunk
}

fn state(reg: &Registry) -> AuthorityState {
    let names = Arc::new(NameTable::from_registry(reg));
    let mut set = ModuleSet::new();
    set.add(crate::authority::terrain::TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), shell(reg))].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names,
        Arc::new(NameTable::from_names(Vec::new())),
        Default::default(),
        Default::default(),
    );
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    st.factory = FactoryHost::open(reg, items, &recipes, 1, None, 0);
    st
}

fn at_o(st: &AuthorityState, d: [i32; 3]) -> BlockId {
    let snap = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .unwrap()
        .1;
    let p = O.offset(d);
    snap.chunks[&ChunkPos::new(0, 0, 0)].get(p.local())
}

fn place(st: &mut AuthorityState, d: [i32; 3], block: &str) {
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    let p = O.offset(d);
    st.world
        .submit(mw_runtime::RawCmd {
            target: TERRAIN_ID.into(),
            player: 1,
            op: rev + 1,
            expected_revision: rev,
            payload: format!("place {} {} {} {block}", p.x, p.y, p.z).into_bytes(),
        })
        .unwrap();
    st.mark_chunk_dirty(ChunkPos::new(0, 0, 0));
}

#[test]
fn the_server_writes_the_formed_look_into_terrain_and_takes_it_back() {
    let reg = registry();
    let id = |n: &str| reg.lookup(&format!("base:{n}")).unwrap();
    let mut st = state(&reg);
    assert_eq!(at_o(&st, [0, 0, 0]), id("fission_core_controller_t3"));
    // 第一刻同步地形、设备成形；第二刻起外观写进地形。
    st.step_factory().unwrap();
    st.step_factory().unwrap();
    assert_eq!(
        at_o(&st, [0, 0, 0]),
        id("fission_core_controller_t3_ready"),
        "成形待机"
    );
    let rev = st.world.revision(TERRAIN_ID).unwrap();
    st.step_factory().unwrap();
    assert_eq!(st.world.revision(TERRAIN_ID).unwrap(), rev, "没有变化不写");
    // 拆掉一格外壳：设备不成形，控制器回到本名。
    place(&mut st, [2, -1, 2], "base:air");
    st.step_factory().unwrap();
    st.step_factory().unwrap();
    assert_eq!(at_o(&st, [0, 0, 0]), id("fission_core_controller_t3"));
}
