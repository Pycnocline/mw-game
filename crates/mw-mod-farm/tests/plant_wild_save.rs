//! 树苗多阶段成长、自然植物垂向生长、堆肥催熟与 `MWS1`/`MWS2`/`MWP1` 存档迁移测试。

use mw_genome::Enc;
use mw_mod_farm::host::{
    empty_farm, growth_edit, has_adjacent_water, use_kind, CompostResult, FarmHost, Grid,
    PlantBlock, Saplings, SharedSite, UseKind, WildGrowthStep, WildPlantKind, SAPLING_RETRY_MS,
    SAPLING_STAGES,
};
use mw_runtime::System;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;

const WATER: BlockId = BlockId(2);

#[derive(Default)]
struct WaterGrid {
    chunks: BTreeMap<ChunkPos, Chunk>,
}

impl WaterGrid {
    fn load(&mut self, pos: ChunkPos) -> &mut Chunk {
        self.chunks.entry(pos).or_default()
    }
    fn set(&mut self, pos: BlockPos, id: BlockId) {
        self.load(pos.chunk()).set(pos.local(), id);
    }
}

impl Grid for WaterGrid {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }
    fn is_water(&self, block: BlockId) -> bool {
        block == WATER
    }
}

#[test]
fn sapling_stages_water_boost_compost_and_space_retry() {
    let pos = BlockPos::new(5, 2, 5);
    let mut dry_grid = WaterGrid::default();
    dry_grid.load(ChunkPos::new(0, 0, 0));
    let mut wet_grid = WaterGrid::default();
    wet_grid.set(pos.offset([1, 0, 0]), WATER);
    assert!(has_adjacent_water(&wet_grid, pos));

    let mut dry = Saplings::default();
    let mut wet = Saplings::default();
    dry.plant_seeded(pos, 0, 7);
    wet.plant_seeded(pos, 0, 7);
    let first_due = dry.view(pos).unwrap().due_ms;
    assert_eq!(dry.view(pos).unwrap().stage, 0);

    // 推进到阶段 0 结束：进入阶段 1 时近水树苗耗时为干燥树苗 80%。
    dry.step_all(first_due, 7, &dry_grid, |_| false);
    wet.step_all(first_due, 7, &wet_grid, |_| true);
    assert_eq!(dry.view(pos).unwrap().stage, 1);
    let d1 = dry.view(pos).unwrap().due_ms - first_due;
    let w1 = wet.view(pos).unwrap().due_ms - first_due;
    assert_eq!(w1, (d1 * 80 / 100).max(1));

    // 空间受阻重试：15s ± 20%，保留 planted_ms 与最后阶段。
    let mut host = FarmHost::new();
    let planted = 2_000;
    host.defer_sapling(pos, 100_000, 7, planted);
    let st = host.sapling(pos).unwrap();
    assert_eq!(st.planted_ms, planted);
    assert_eq!(st.stage, SAPLING_STAGES - 1);
    assert_eq!(st.blocked, Some(PlantBlock::Space));
    let retry = st.due_ms - 100_000;
    assert!((SAPLING_RETRY_MS * 80 / 100..=SAPLING_RETRY_MS * 120 / 100).contains(&retry));

    // 堆肥催熟返回 AdvancedStage 或 Shortened。
    let mut saw_adv = false;
    let mut saw_short = false;
    for seed in 0..40i64 {
        let mut s = Saplings::default();
        s.plant_seeded(pos, 0, seed);
        match s.compost(pos, 1_000, seed) {
            CompostResult::AdvancedStage => saw_adv = true,
            CompostResult::Shortened(ms) if ms >= 20_000 => saw_short = true,
            _ => {}
        }
    }
    assert!(saw_adv && saw_short);
}

#[test]
fn wild_plants_grow_respect_limits_water_and_compost() {
    assert_eq!(
        use_kind("base:sand", Some("cactus")),
        Some(UseKind::PlantWild(WildPlantKind::Cactus))
    );
    assert_eq!(
        use_kind("base:reed", Some("compost")),
        Some(UseKind::FeedWild)
    );
    assert_eq!(
        use_kind("base:leaves", Some("leaf_vine")),
        Some(UseKind::PlantWild(WildPlantKind::Vine))
    );

    let root = BlockPos::new(4, 5, 4);
    let mut host = FarmHost::new();
    host.plant_wild(root, WildPlantKind::Cactus, 0, 11);
    let st = host.wild_plant(root).unwrap();
    assert!((2..=4).contains(&st.max_height));

    let mut world = BTreeMap::new();
    world.insert(root.offset([0, -1, 0]), "base:sand".to_owned());
    world.insert(root, "base:cactus".to_owned());
    let mut grown = 1;
    let mut now = st.due_ms;
    loop {
        let edit = {
            let name_at = |p: BlockPos| {
                Some(
                    world
                        .get(&p)
                        .cloned()
                        .unwrap_or_else(|| "base:air".to_owned()),
                )
            };
            host.wild_step(root, now, 11, false, &name_at)
        };
        let Some((p, blk)) = edit else {
            break;
        };
        assert_eq!(blk, "base:cactus");
        world.insert(p, blk.to_owned());
        grown += 1;
        now = host.wild_plant(root).unwrap().due_ms;
    }
    assert_eq!(grown, st.max_height);
    assert_eq!(host.wild_plant(root), None, "达到上限后停止跟踪");

    // 芦苇缺水受阻。
    let reed = BlockPos::new(8, 5, 8);
    let mut rhost = FarmHost::new();
    rhost.plant_wild(reed, WildPlantKind::Reed, 0, 13);
    let due = rhost.wild_plant(reed).unwrap().due_ms;
    let reed_world = |p: BlockPos| {
        Some(if p == reed {
            "base:reed".to_owned()
        } else if p == reed.offset([0, -1, 0]) {
            "base:dirt".to_owned()
        } else {
            "base:air".to_owned()
        })
    };
    assert_eq!(rhost.wild_step(reed, due, 13, false, &reed_world), None);
    assert_eq!(
        rhost.wild_plant(reed).unwrap().blocked,
        Some(PlantBlock::Dry)
    );
    assert_eq!(
        growth_edit(13, reed, rhost.wild_plant(reed).unwrap(), &reed_world),
        WildGrowthStep::Blocked(PlantBlock::Dry)
    );

    // 堆肥催熟自然植物。
    let mut saw_adv = false;
    let mut saw_short = false;
    for seed in 0..40i64 {
        let mut h = FarmHost::new();
        h.plant_wild(reed, WildPlantKind::Vine, 0, seed);
        match h.feed_wild(reed, 1_000, seed) {
            CompostResult::AdvancedStage => saw_adv = true,
            CompostResult::Shortened(ms) if ms > 0 => saw_short = true,
            _ => {}
        }
    }
    assert!(saw_adv && saw_short);
}

#[test]
fn migrates_mws1_and_roundtrips_mws2_and_mwp1() {
    let fresh = empty_farm(&SharedSite::new());
    let sap_pos = BlockPos::new(3, 4, 5);
    let wild_pos = BlockPos::new(6, 7, 8);
    let mut e = Enc::default();
    e.u32(5).bytes(&fresh.save()).u32(0);
    e.u32(u32::from_le_bytes(*b"MWS1")).u32(1);
    let mut at = Vec::new();
    mw_runtime::put3(&mut at, [sap_pos.x, sap_pos.y, sap_pos.z]);
    for b in at {
        e.u8(b);
    }
    e.u64(123_456);
    let mut host = FarmHost::new();
    host.load(Some(&e.finish())).unwrap();
    let migrated = host.sapling(sap_pos).unwrap();
    assert_eq!(migrated.planted_ms, 0);
    assert_eq!(migrated.stage, SAPLING_STAGES - 1);
    assert_eq!(migrated.due_ms, 123_456);
    assert_eq!(migrated.blocked, None);

    host.plant_wild(wild_pos, WildPlantKind::Reed, 500, 9);
    let wild_before = host.wild_plant(wild_pos).unwrap();
    let mut restored = FarmHost::new();
    restored.load(Some(&host.save())).unwrap();
    assert_eq!(restored.sapling(sap_pos), Some(migrated));
    assert_eq!(restored.wild_plant(wild_pos), Some(wild_before));
}
