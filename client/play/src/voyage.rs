//! 远行在单机宿主里的接线。规则在 `mw-voyage`。

mod port;
#[cfg(test)]
mod tests;
pub(crate) mod travel;

use crate::saving::Saving;
use mw_runtime::StateStore;
use mw_voyage::station::{Station, DOMAIN};

use crate::dimension_travel::DimensionRegistry;
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

/// 读本维度的站点记录；读不出时记一行，当作没去过。
pub(crate) fn open(saving: Option<&Saving>) -> Station {
    let read = saving.map(|s| s.with_store(|st| st.read_state(DOMAIN)));
    let station = match read {
        Some(Ok(Some(bytes))) => Station::decode(&bytes),
        Some(Err(e)) => Err(e.to_string()),
        _ => Ok(Station::default()),
    };
    station.unwrap_or_else(|e| {
        eprintln!("存档里的远行站点读不出：{e}");
        Station::default()
    })
}

/// 写本维度的站点记录，什么都没有就删掉这个域。
pub(crate) fn save(station: &Station, store: &mut dyn StateStore) -> Result<(), String> {
    if station.is_empty() {
        store.remove_state(DOMAIN)
    } else {
        store.write_state(DOMAIN, &station.encode())
    }
    .map_err(|e| e.to_string())
}

/// 每一局都认得的外域维度与试验地块。
pub(crate) fn dimensions() -> DimensionRegistry {
    let mut registry = DimensionRegistry::default();
    let id = DimensionId::parse(mw_voyage::FAR_DIMENSION).expect("远外域标识");
    let def = DimensionDef {
        id,
        pin: GeneratorPin {
            preset: mw_voyage::FAR_PRESET.into(),
            ..GeneratorPin::default()
        },
        spawn: None,
    };
    registry.register(def).expect("远外域只登记一次");
    crate::pocket::register(&mut registry);
    registry
}

#[cfg(test)]
mod registry_tests {
    use crate::game::VoxelGame;
    use mw_stream::StreamConfig;
    use mw_world::BlockRegistry;

    #[test]
    fn a_new_game_knows_the_far_region_and_can_go_there() {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::new(5, cfg).expect("open");
        assert!(g
            .known_dimensions()
            .iter()
            .any(|d| d.as_str() == mw_voyage::FAR_DIMENSION));
        let arrival = g.dim_command("far").expect("换到远外域");
        assert!(arrival.created);
        assert!(g.registry.lookup("base:ore_tungsten").is_some());
    }

    /// 外域的物品表必须和主世界一字不差：背包、界面和存档里的编号跨维度通用。
    #[test]
    fn the_far_region_uses_the_same_item_table_as_home() {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::new(5, cfg).expect("open");
        let keys = |g: &VoxelGame| {
            let items = g.items();
            items
                .ids()
                .map(|id| items.get(id).key.clone())
                .collect::<Vec<_>>()
        };
        let home = keys(&g);
        g.dim_command("far").expect("换到远外域");
        assert_eq!(keys(&g), home);
    }
}
