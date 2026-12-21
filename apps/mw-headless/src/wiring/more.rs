//! 扩展玩法与服务的命令样例。
use super::Scenario;
pub(super) fn more() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "module/survey",
            id: "base:survey",
            add: |s| {
                s.add(mw_mod_survey::SurveyModule::default());
            },
            ms: 250,
            commands: &["discover deposit 0 4 0", "reveal 0 0 2"],
        },
        Scenario {
            name: "module/waypoints",
            id: "base:waypoints",
            add: |s| {
                s.add(mw_mod_waypoints::WaypointsModule);
            },
            ms: 250,
            commands: &["add 1 2 3 base", "beam 1 0", "select 1"],
        },
        Scenario {
            name: "module/worldext",
            id: "base:worldext",
            add: |s| {
                s.add(mw_mod_worldext::WorldExtModule);
            },
            ms: 500,
            commands: &["open 2", "generate home 0 3 0"],
        },
        Scenario {
            name: "module/settle",
            id: "base:settle",
            add: |s| {
                s.add(mw_mod_settle::SettleModule::default());
            },
            ms: 500,
            commands: &["touch 1", "schedule 1 200"],
        },
        Scenario {
            name: "module/husbandry",
            id: "base:husbandry",
            add: |s| {
                s.add(mw_mod_husbandry::HusbandryModule);
            },
            ms: 300000,
            commands: &[
                "queen field shade",
                "adult dairy",
                "feed 360",
                "pod 128 300",
            ],
        },
        Scenario {
            name: "module/culture",
            id: "base:culture",
            add: |s| {
                s.add(mw_mod_culture::CultureModule);
            },
            ms: 180000,
            commands: &[
                "place 0 0 0",
                "inoculate 0 0 0 yeast",
                "stock 0 0 0 fruit_puree 40",
                "stock 0 0 0 water 40",
                "stock 0 0 0 fluid_extract 120",
                "sample 0 0 0 field steady t1 work",
            ],
        },
        Scenario {
            name: "module/gates",
            id: "base:gates",
            add: |s| {
                s.add(mw_mod_gates::GatesModule);
            },
            ms: 5000,
            commands: &["trial 1 20", "trial 1 40"],
        },
        Scenario {
            name: "module/combat",
            id: "base:combat",
            add: |s| {
                s.add(mw_mod_combat::CombatModule);
            },
            ms: 5000,
            commands: &[
                "spawn 1 base:mob_wanderer 1 0 0 20 0 5",
                "turret 0 0 0 1 1000",
            ],
        },
        Scenario {
            name: "module/magic",
            id: "base:magic",
            add: |s| {
                s.add(mw_mod_magic::MagicModule);
            },
            ms: 63000,
            commands: &["brew rigid 20", "rite base:sample 3 1 4 500 rigid 10"],
        },
        Scenario {
            name: "module/endgame",
            id: "base:endgame",
            add: |s| {
                s.add(mw_mod_endgame::EndgameModule);
            },
            ms: 10000,
            commands: &["place 0 0 0 collector 3", "power 0 0 0 60"],
        },
        Scenario {
            name: "module/automation",
            id: "base:automation",
            add: |s| {
                s.add(mw_mod_automation::AutomationModule);
            },
            ms: 5000,
            commands: &[
                "place 0 0 0 1 7",
                "watch 0 0 0 base:coal 20",
                "stock 0 0 0 base:coal 5",
            ],
        },
        Scenario {
            name: "module/gear",
            id: "base:gear",
            add: |s| {
                s.add(mw_mod_gear::GearModule);
            },
            ms: 6000,
            commands: &[
                "tool_craft 1 pickaxe iron wood wood",
                "tool_use 1 400",
                "tool_repair 1 2",
                "bag_add 1 cloth",
                "lamp_add 1 2 0 5 0 east",
                "lamp_switch 1 1",
            ],
        },
        Scenario {
            name: "module/economy",
            id: "base:economy",
            add: |s| {
                s.add(mw_mod_economy::EconomyModule);
            },
            ms: 1200000,
            commands: &[
                "observe 1 1 place base:crusher",
                "observe 2 1 obtain base:torch",
                "claim crusher",
                "claim torch",
                "open 1 0",
                "buy wire 1",
            ],
        },
        Scenario {
            name: "module/chronicle",
            id: "base:chronicle",
            add: |s| {
                s.add(mw_mod_chronicle::ChronicleModule);
            },
            ms: 3000,
            commands: &[
                "base 1 workshop 1",
                "anchor 1 1",
                "record 1 1 2 3 base:stone",
                "stock 1 base:wire 42",
                "notify 1 1 lost 1",
                "!库存 base:wire workshop",
            ],
        },
    ]
}
