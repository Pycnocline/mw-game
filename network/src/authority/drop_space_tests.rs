//! 联机掉落物空间隔离、跨区块迁移、真实 Y=12 平台与无玩法包/工厂包一致性测试。

use super::block_table::BlockTable;
use super::drop_space::{plan_pickup, ServerSpaceDrops};
use super::{
    drop_field::ServerDropField,
    pack_wire,
    publish::group_drops_with_meta,
    state::AuthorityState,
    terrain::{TerrainModule, TERRAIN_ID},
};
use mw_mod_drops::{DropLocation, DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, PackPlan, RawCmd, WorldConfig};
use mw_session::PlayerId;
use mw_wire::{decode_drop_any, decode_drop_meta, DecodedDrop, DROP_DEFAULT_DIM};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

fn make_blocks() -> (Registry, Arc<NameTable>, Arc<BlockTable>) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid(mw_factory_host::VACUUM_BLOCK, 1))
        .unwrap();
    let names = Arc::new(NameTable::from_registry(&reg));
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(names.names(), &items).unwrap());
    (reg, names, table)
}

fn build_platform_world(plan: PackPlan, platform_y: i32) -> (AuthorityState, ServerDropField) {
    let (reg, blocks, table) = make_blocks();
    let items = Arc::new(NameTable::from_names(vec!["base:stone".into()]));
    let mut chunk = Chunk::filled(AIR);
    for x in 0..8 {
        for z in 0..8 {
            chunk.set(
                BlockPos::new(x, platform_y, z).local(),
                reg.lookup("base:stone").unwrap(),
            );
        }
    }
    let field = ServerDropField::with_table(Arc::clone(&table));
    let space_drops = ServerSpaceDrops::default();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*blocks).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    pack_wire::add_drops_with_field(
        &mut set,
        Some(&plan),
        &blocks,
        None,
        Arc::new(field.clone()),
        Arc::new(space_drops.clone()),
        mw_mod_drops::SimGate::new(),
    );
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let pub_map = Arc::new(std::sync::RwLock::new(BTreeMap::new()));
    let mut st = AuthorityState::for_test(world, blocks, items, pub_map, BTreeMap::new());
    st.block_table = table;
    st.drop_field = field.clone();
    st.space_drops = space_drops;
    st.sync_drop_fields();
    (st, field)
}

fn empty_plan() -> PackPlan {
    PackPlan {
        ordered: Vec::new(),
    }
}

fn factory_plan() -> PackPlan {
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect();
    PackPlan { ordered }
}

#[test]
fn platform_y12_lands_and_falls_identically_with_and_without_factory_pack() {
    let run = |plan: PackPlan| -> (f32, f32, f32) {
        let (mut st, _field) = build_platform_world(plan, 11);
        let rev = st.world.revision(DROPS_ID).unwrap();
        st.world
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player: 1,
                op: 1,
                expected_revision: rev,
                payload: b"spawn 4500 14500 4500 2000 0 0 0 3 0".to_vec(),
            })
            .unwrap();
        for _ in 0..40 {
            st.step_world().unwrap();
        }
        let landed = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        assert_eq!(landed.drops.len(), 1);
        let y_on_platform = landed.drops[0].pos[1];
        let x_slide = landed.drops[0].pos[0];
        assert!(
            (12.0..12.4).contains(&y_on_platform),
            "expected drop resting on Y=12 top, got {y_on_platform}"
        );
        // 拆掉整块平台后掉落物必须下落，不能停在空中或被默认 Y=0 挡住。
        let mut lines = Vec::new();
        for x in 0..8 {
            for z in 0..8 {
                lines.push(format!("place {x} 11 {z} base:air"));
            }
        }
        let trev = st.world.revision(TERRAIN_ID).unwrap();
        st.world
            .submit(RawCmd {
                target: TERRAIN_ID.into(),
                player: 1,
                op: 2,
                expected_revision: trev,
                payload: lines.join("\n").into_bytes(),
            })
            .unwrap();
        st.sync_drop_fields();
        for _ in 0..40 {
            st.step_world().unwrap();
        }
        let fallen = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        let y_after_break = fallen.drops[0].pos[1];
        assert!(
            y_after_break < 0.0,
            "drop must fall through empty void after breaking Y=12 platform, got {y_after_break}"
        );
        (x_slide, y_on_platform, y_after_break)
    };

    let base = run(empty_plan());
    let with_factory = run(factory_plan());
    assert!(
        (base.0 - with_factory.0).abs() < 1e-5
            && (base.1 - with_factory.1).abs() < 1e-5
            && (base.2 - with_factory.2).abs() < 1e-5,
        "pack installation must not alter gravity, collision, or friction: {base:?} vs {with_factory:?}"
    );
}

#[test]
fn cabin_drop_carries_meta_isolates_spaces_and_transfers_cleanly() {
    let (mut st, _) = build_platform_world(empty_plan(), 0);
    let rev = st.world.revision(DROPS_ID).unwrap();
    // 在 space:7 内生成 3 件物品，并在普通世界相同局部坐标下不能混淆。
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: rev,
            payload: b"spawn_in 2000 1500 2000 0 0 0 0 3 500 base:overworld 1 7 space:7".to_vec(),
        })
        .unwrap();
    let snap = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(
        snap.location_of(0),
        DropLocation::in_space(DROP_DEFAULT_DIM, 7)
    );

    // 普通世界玩家不能拾取 space:7 内相同局部坐标的掉落物。
    let mut expect = Vec::new();
    let err = plan_pickup(&st, PlayerId(10), 0, 0, &mut expect);
    assert!(err.is_err(), "overworld player must not pick up cabin drop");

    // `group_drops_with_meta` 在空间未加载时不会把局部坐标误当成普通世界坐标发布。
    let grouped = group_drops_with_meta(
        snap,
        &st.items,
        true,
        DROP_DEFAULT_DIM,
        &st.decks,
        1250,
        3,
        |_| true,
    )
    .unwrap();
    assert!(grouped.is_empty());

    // 出舱交接：使用 `move_loc` 原子切换到普通世界，稳定编号与件数不变。
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 2,
            expected_revision: rev,
            payload: b"move_loc 0 18000 12500 2000 1000 0 0 base:overworld 0 base:world".to_vec(),
        })
        .unwrap();
    let after = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    assert_eq!(after.drops.len(), 1);
    assert_eq!(after.drops[0].id, 0);
    assert_eq!(after.drops[0].count, 3);
    assert!(after.location_of(0).is_overworld());
    // 跨维度不得拾取普通世界掉落物（即使同为 space: None）。
    st.cur_dim = mw_worldgen::dimension::DimensionId::parse("base:other").unwrap();
    let mut cross_dim = Vec::new();
    assert!(
        plan_pickup(&st, PlayerId(10), 0, 0, &mut cross_dim).is_err(),
        "non-main dimension player must not pick up overworld drop"
    );
    st.cur_dim = mw_worldgen::dimension::DimensionId::main();
    let grouped = group_drops_with_meta(
        after,
        &st.items,
        true,
        DROP_DEFAULT_DIM,
        &st.decks,
        1250,
        4,
        |_| true,
    )
    .unwrap();
    let chunk1 = mw_world::ChunkPos::new(1, 0, 0);
    let entity = &grouped[&chunk1][&0];
    let decoded = decode_drop_any(&entity.data, st.items.names().len() as u32).unwrap();
    assert!(matches!(decoded, DecodedDrop::Legacy(p) if p.count == 3));
    // 非默认参考系携带完整的 v2 扩展元数据（维度、参考系、采样时刻与版本）。
    let rev = st.world.revision(DROPS_ID).unwrap();
    st.world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 3,
            expected_revision: rev,
            payload: b"move_loc 0 18000 12500 2000 0 0 0 base:overworld 0 custom:frame".to_vec(),
        })
        .unwrap();
    let framed = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let grouped = group_drops_with_meta(
        framed,
        &st.items,
        true,
        DROP_DEFAULT_DIM,
        &st.decks,
        1250,
        4,
        |_| true,
    )
    .unwrap();
    let meta = decode_drop_meta(&grouped[&chunk1][&0].data, st.items.names().len() as u32).unwrap();
    assert_eq!(meta.dim, DROP_DEFAULT_DIM);
    assert_eq!(meta.frame, "custom:frame");
    assert_eq!(meta.space_id, None);
    assert_eq!(meta.time_ms, 1250);
    assert_eq!(meta.version, 4);
    assert_eq!(meta.count, 3);
}
