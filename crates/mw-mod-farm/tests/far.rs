//! 离原点很远时，地块、树苗和自然植物的存读档与成长要和原点处一样（Issue #2474）。

use mw_mod_farm::host::{FarmHost, WildPlantKind};
use mw_mod_farm::{FarmModule, FarmSnapshot, Pos, FARM_ID};
use mw_runtime::{Coord, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use mw_world::BlockPos;

/// 水平偏移；64 位下再加测超出 32 位的位置。
fn far() -> Vec<Coord> {
    let blocks: &[i64] = if std::mem::size_of::<Coord>() > 4 {
        &[0, 2_147_487_744, 99_900_000_000, -99_900_000_000]
    } else {
        &[0, 1_000_000_000, -1_000_000_000]
    };
    blocks
        .iter()
        .filter_map(|&v| Coord::try_from(v).ok())
        .collect()
}

fn world() -> World {
    let mut set = ModuleSet::new();
    set.add(FarmModule);
    set.build(WorldConfig::default()).unwrap()
}

#[test]
fn plots_keep_their_position_through_commands_and_reload() {
    for off in far() {
        let mut w = world();
        let at = Pos::new(off, 70, -off);
        let line = format!("till {},70,{}", at.x, at.z);
        w.submit(RawCmd {
            target: FARM_ID.into(),
            expected_revision: w.snapshot::<FarmSnapshot>().unwrap().0,
            op: 1,
            player: 2,
            payload: line.into_bytes(),
        })
        .unwrap();
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut next = world();
        next.load(&mut store).unwrap();
        assert_eq!(w.digest(), next.digest(), "偏移 {off}");
        // 同一格再翻一次要被拒绝，说明读回的键还是原位置。
        let again = next.submit(RawCmd {
            target: FARM_ID.into(),
            expected_revision: next.snapshot::<FarmSnapshot>().unwrap().0,
            op: 2,
            player: 2,
            payload: format!("till {},70,{}", at.x, at.z).into_bytes(),
        });
        assert!(again.is_err(), "偏移 {off}");
    }
}

#[test]
fn saplings_and_wild_plants_persist_far_away() {
    for off in far() {
        let sapling = BlockPos::new(off, 4, -off);
        let cactus = BlockPos::new(off, 8, -off);
        let mut host = FarmHost::new();
        host.defer_sapling(sapling, 100_000, 7, 2_000);
        host.plant_wild(cactus, WildPlantKind::Cactus, 500, 9);
        let mut restored = FarmHost::new();
        restored.load(Some(&host.save())).unwrap();
        assert_eq!(
            restored.sapling(sapling),
            host.sapling(sapling),
            "偏移 {off}"
        );
        assert_eq!(
            restored.wild_plant(cactus),
            host.wild_plant(cactus),
            "偏移 {off}"
        );
        assert!(restored.sapling(sapling).is_some());
    }
}
