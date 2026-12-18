//! 无窗口宿主的可执行命令样例。组装与回归基准复用同一份模块清单。
use super::{machine, structure, Scenario};
pub(super) fn catalog() -> Vec<Scenario> {
    let mut out = vec![
        Scenario {
            name: "module/power",
            id: "base:power",
            add: |s| {
                s.add(mw_mod_power::PowerModule::new(mw_mod_power::Strategy::Flow));
            },
            ms: 2000,
            commands: &["supply 0 20", "demand 0 20"],
        },
        Scenario {
            name: "module/block_power",
            id: "base:block_power",
            add: |s| {
                s.add(mw_mod_power::BlockPowerModule);
            },
            ms: 150000,
            commands: &[
                "place 0 0 0 base:solar_panel_t1",
                "place 1 0 0 base:cable",
                "place 2 0 0 base:battery",
                "place 3 0 0 base:generator",
                "place 3 0 1 base:cable",
                "fuel 3 0 0 base:coal 2",
            ],
        },
        Scenario {
            name: "module/machine",
            id: "base:machine",
            add: |s| {
                s.add(machine());
            },
            ms: 5000,
            commands: &[
                "place_machine 3 0 2 1 2 64",
                "power 200",
                "insert 3 0 2 1 6",
                "order 3 0 2 1 3",
                "place_rack 7 0 0 4 500",
                "rack_put 7 0 0 3",
            ],
        },
        Scenario {
            name: "module/structure",
            id: "base:structure",
            add: |s| {
                s.add(structure(vec![]));
            },
            ms: 300,
            commands: &[
                "place 0 5 0 base:kiln_ctrl",
                "place 1 5 0 base:kiln_brick",
                "place -1 5 0 base:kiln_port",
            ],
        },
        Scenario {
            name: "module/logistics",
            id: "base:logistics",
            add: |s| {
                s.add(mw_mod_logistics::LogisticsModule);
            },
            ms: 6000,
            commands: &[
                "chest_add 0 0 0 27 64",
                "chest_add 2 0 0 27 64",
                "chest_put 0 0 0 1 64",
                "link_item 0 0 0 2 0 0 1 1",
            ],
        },
        Scenario {
            name: "module/vault",
            id: "base:vault",
            add: |s| {
                s.add(mw_mod_vault::VaultModule);
            },
            ms: 1000,
            commands: &[
                "place 0 0 0 vault_hub_core",
                "place 1 0 0 vault_line_trunk",
                "place 1 1 0 vault_term",
                "place 2 0 0 vault_rack",
                "disk_add 2 0 0 item 1",
                "insert 1 1 1 0 item 42 500",
                "extract 1 1 1 0 item 42 120",
            ],
        },
        Scenario {
            name: "module/fluidfield",
            id: "base:fluidfield",
            add: |s| {
                s.add(mw_mod_fluidfield::FluidFieldModule);
            },
            ms: 20000,
            commands: &["field_add 0 0 water 100000 200", "draw 0 0"],
        },
        Scenario {
            name: "module/drops",
            id: "base:drops",
            add: |s| {
                s.add(mw_mod_drops::DropsModule);
            },
            ms: 3000,
            commands: &["scatter 0 4000 0 1 512 400"],
        },
        Scenario {
            name: "module/diet",
            id: "base:diet",
            add: |s| {
                s.add(mw_mod_diet::DietModule);
            },
            ms: 240000,
            commands: &[
                "player_join 1",
                "kitchen_process 榨",
                "bag_put 1 base:produce_berry 12",
                "prepare 1 base:dish_drink_berry",
            ],
        },
        Scenario {
            name: "module/farm",
            id: "base:farm",
            add: |s| {
                s.add(mw_mod_farm::FarmModule);
            },
            ms: 600000,
            commands: &[
                "wild berry",
                "wild fiber",
                "take base:fiber 1",
                "plant 1 base:crop_wheat",
                "supply 30 200000",
                "greenhouse 0 base:crop_wheat 4",
            ],
        },
        Scenario {
            name: "module/thermal",
            id: "base:thermal",
            add: |s| {
                s.add(mw_mod_thermal::ThermalModule);
            },
            ms: 60000,
            commands: &[
                "boiler_add 1 3 4000 180 180",
                "fuel_add 1 coal 10",
                "turbine_add 1 iron 1 200 120 200",
                "solar_add 2 20",
                "wind_add 3 16 10 0",
            ],
        },
        Scenario {
            name: "module/gridstore",
            id: "base:gridstore",
            add: |s| {
                s.add(mw_mod_gridstore::GridStoreModule);
            },
            ms: 10000,
            commands: &[
                "cabinet_add 1 1",
                "cabinet_mode 1 100 0",
                "pumped_add 10 1000 10 bookkeep",
                "pumped_mode 10 90 0",
                "line_add 1 2 2 1",
            ],
        },
        Scenario {
            name: "module/reactor",
            id: "base:reactor",
            add: |s| {
                s.add(mw_mod_reactor::ReactorModule);
            },
            ms: 10000,
            commands: &["place 0 0 0 fission", "rod 0 0 0 2 2"],
        },
        Scenario {
            name: "module/research",
            id: "base:research",
            add: |s| {
                s.add(mw_mod_research::ResearchModule);
            },
            ms: 9000,
            commands: &[
                "compute_set 700",
                "tier_set 3",
                "material_add control_board_t1 1",
                "enqueue 3 research.press_t3",
                "bench_sample 3 1",
            ],
        },
        Scenario {
            name: "module/claims",
            id: "base:claims",
            add: |s| {
                s.add(mw_mod_claims::ClaimsModule);
            },
            ms: 10000,
            commands: &["team base", "claim 0 0", "home_set 4 5 6", "home"],
        },
    ];
    out.extend(super::more::more());
    out
}
