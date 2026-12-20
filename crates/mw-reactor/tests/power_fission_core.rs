//! 裂变堆芯玩法验收：读分片，驱动 `power_fission_core` 公开接口与 `fission::Core`。
//! 期望值按 Issue 说明列手工推导（例如 20 × 7,200 = 144,000 单位），不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_reactor::fission::{Cell, Core, Event, Layout, Mode};
use mw_reactor::power_fission_core::*;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-fission-core/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(s: &Shard, id: &str, key: &str) -> u64 {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].as_u64().unwrap()
}

fn board(cells: &[(usize, usize, Cell)]) -> Layout {
    let mut l = Layout::default();
    for &(r, c, kind) in cells {
        l.cells[r][c] = kind;
    }
    l
}

/// 燃料棒在（2,2），四周四块散热片。
fn single_rod() -> Layout {
    board(&[
        (2, 2, Cell::Rod),
        (1, 2, Cell::Sink),
        (3, 2, Cell::Sink),
        (2, 1, Cell::Sink),
        (2, 3, Cell::Sink),
    ])
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-fission-core").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 6);
    for id in [
        CONTROLLER_ID,
        ROD_ID,
        MODERATOR_ID,
        SINK_ID,
        CASING_ID,
        SPENT_ID,
    ] {
        assert!(s.entries.iter().any(|e| e.id == id), "{id}");
    }
}

#[test]
fn shard_numbers_match_description() {
    let s = shard();
    let c = "base:fission_core_controller_t3";
    assert_eq!(num(&s, c, "grid_rows"), 5);
    assert_eq!(num(&s, c, "grid_cols"), 5);
    assert_eq!(num(&s, c, "port_level"), 3);
    assert_eq!(num(&s, c, "shell_capacity_heat"), 9_600);
    let r = "base:fission_fuel_rod";
    assert_eq!(
        (num(&s, r, "base_power"), num(&s, r, "base_heat")),
        (20, 12)
    );
    assert_eq!(num(&s, r, "full_power_seconds"), 7_200);
    let e = s.entries.iter().find(|e| e.id == r).unwrap();
    assert_eq!(e.fields["recipes"][0]["ms"], 7_200_000);
    assert_eq!(
        num(&s, "base:fission_moderator", "adjacent_rod_power_bonus_pct"),
        25
    );
    assert_eq!(num(&s, "base:fission_moderator", "heat"), 0);
    assert_eq!(num(&s, "base:fission_heat_sink", "absorb_heat_per_s"), 10);
}

#[test]
fn constants_match_description() {
    assert_eq!((GRID, PORT_LEVEL), (5, 3));
    assert_eq!(SHELL_CAPACITY_HEAT, 9_600);
    assert_eq!((ROD_BASE_POWER, ROD_BASE_HEAT), (20, 12));
    assert_eq!(mw_reactor::fission::ROWS, GRID);
    assert_eq!(mw_reactor::fission::COLS, GRID);
    assert_eq!(
        mw_reactor::fission::SHELL_CAPACITY_MHEAT,
        SHELL_CAPACITY_HEAT as i64 * 1_000
    );
}

#[test]
fn moderator_adds_a_quarter_of_base_power() {
    assert_eq!(moderated_power(0), 20);
    assert_eq!(moderated_power(1), 25); // 20 + 20 × 25%
    assert_eq!(moderated_power(2), 30);
    // 燃料棒在（2,2），慢化块在（1,2）（3,2），散热片在（2,1）（2,3）。
    let l = board(&[
        (2, 2, Cell::Rod),
        (1, 2, Cell::Moderator),
        (3, 2, Cell::Moderator),
        (2, 1, Cell::Sink),
        (2, 3, Cell::Sink),
    ]);
    let s = summarize(&l);
    assert_eq!(s.power, 30);
    assert_eq!(s.shell_heat, -8); // 发热 12，两块散热片各 6，剩余吸热 2 × (10 - 6) = 8 给堆壳降温
    assert_eq!((s.rods, s.sinks, s.moderators), (1, 2, 2));
}

#[test]
fn moderator_produces_no_heat() {
    let with = summarize(&board(&[
        (2, 2, Cell::Rod),
        (2, 1, Cell::Moderator),
        (2, 3, Cell::Sink),
    ]));
    // 唯一的散热片吸 10，其余 2 热进堆壳；慢化块不增加发热。
    assert_eq!(with.shell_heat, 2);
    assert_eq!(with.power, 25);
}

#[test]
fn sink_absorbs_at_most_ten() {
    assert_eq!(sink_split(3), (3, 0));
    assert_eq!(sink_split(10), (10, 0));
    assert_eq!(sink_split(12), (10, 2));
    assert_eq!(sink_split(0), (0, 0));
}

#[test]
fn single_rod_with_four_sinks_stays_cold() {
    let s = summarize(&single_rod());
    assert_eq!(s.power, 20);
    // 发热 12 分给四块散热片，各 3；剩余吸热 4 × 7 = 28，堆壳不升温。
    assert_eq!(s.shell_heat, -28);
    let mut core = Core::new(single_rod());
    let step = core.advance(60_000);
    assert_eq!(step.energy_mu, 20 * 60 * 1_000);
    assert_eq!(core.shell_mheat(), 0);
    assert_eq!(core.mode(), Mode::Full);
}

#[test]
fn rod_runs_7200_seconds_then_stays_as_spent() {
    assert!(!rod_is_spent(7_199));
    assert!(rod_is_spent(7_200));
    let mut core = Core::new(single_rod());
    let step = core.advance(7_199_999);
    assert!(step.events.is_empty());
    assert!(!core.take_spent(2, 2));
    let step = core.advance(1);
    assert_eq!(step.events, vec![Event::RodSpent { row: 2, col: 2 }]);
    // 20 单位/秒 × 7,200 秒 = 144,000 单位 = 144,000,000 毫单位。
    assert_eq!(core.life_half_ms(2, 2), Some(0));
    assert_eq!(core.layout().cells[2][2], Cell::Rod);
    assert_eq!(core.advance(10_000).energy_mu, 0);
    assert!(core.take_spent(2, 2));
    assert_eq!(core.layout().cells[2][2], Cell::Empty);
}

#[test]
fn total_energy_over_rod_life() {
    let mut core = Core::new(single_rod());
    let step = core.advance(7_200_000);
    assert_eq!(step.energy_mu, 144_000_000);
}

#[test]
fn shell_heat_accumulates_on_casing() {
    // 无散热片：12 热/秒全部进入堆壳。
    let mut core = Core::new(board(&[(2, 2, Cell::Rod)]));
    core.advance(100_000);
    assert_eq!(core.shell_mheat(), 1_200_000);
    assert_eq!(shell_permille(1_200), 125);
    assert_eq!(shell_permille(20_000), 1_000);
}
