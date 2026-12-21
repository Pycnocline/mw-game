//! 改装台与熟练度的玩法验收。

use super::entry;
use mw_items::tools_misc_later_2::mastery::*;
use mw_items::tools_misc_later_2::modbench::*;

#[test]
fn mod_bench_60s_needs_power_and_kit_once_per_tool() {
    assert_eq!(MOD_BENCH_MS, 60_000);
    assert_eq!(entry("base:mod_bench")["fields"]["duration_ms"], 60_000);
    let mut b = ModBench::default();
    let mut tool = ToolMods::default();
    let mut kits = 0;
    assert_eq!(b.start(&tool, &mut kits), Err(StartError::NoKit));
    kits = 2;
    assert_eq!(b.start(&tool, &mut kits), Ok(()));
    assert_eq!(kits, 1, "开始即消耗 1 个套件");
    assert_eq!(b.start(&tool, &mut kits), Err(StartError::Busy));
    assert!(!b.advance(30_000, true, &mut tool));
    assert!(!b.advance(10_000, false, &mut tool), "断电不计时");
    assert_eq!(b.progress_ms(), Some(30_000));
    assert!(!b.advance(29_999, true, &mut tool));
    assert!(b.advance(1, true, &mut tool));
    assert_eq!((tool.extra_slots, tool.modded), (1, true));
    assert_eq!(b.progress_ms(), None);
    assert_eq!(b.start(&tool, &mut kits), Err(StartError::AlreadyModded));
    assert_eq!(kits, 1, "失败不消耗套件");
    assert!(!b.advance(1000, true, &mut tool));
}

#[test]
fn mastery_rewards_levels_2_to_5() {
    assert_eq!(bonus_at(1), Bonus::default());
    assert_eq!(
        bonus_at(2),
        Bonus {
            extra_slots: 1,
            efficiency_pct: 0,
            temper: false
        }
    );
    assert_eq!(
        bonus_at(3),
        Bonus {
            extra_slots: 1,
            efficiency_pct: 10,
            temper: false
        }
    );
    assert_eq!(
        bonus_at(4),
        Bonus {
            extra_slots: 2,
            efficiency_pct: 10,
            temper: false
        }
    );
    assert_eq!(
        bonus_at(5),
        Bonus {
            extra_slots: 2,
            efficiency_pct: 10,
            temper: true
        }
    );
    assert_eq!(
        (apply_efficiency(100, 2), apply_efficiency(100, 3)),
        (100, 110)
    );
    assert_eq!(
        apply_efficiency(45, 4),
        49,
        "45 × 110 ÷ 100 = 49.5 向下取整"
    );
    assert_eq!(temper(3, 5, false), (4, true));
    assert_eq!(temper(3, 5, true), (3, true), "仅一次");
    assert_eq!(temper(3, 4, false), (3, false));
    assert_eq!(
        entry("base:mastery_level_3")["fields"]["efficiency_pct"],
        10
    );
    assert_eq!(entry("base:mastery_level_5")["fields"]["once"], true);
}

#[test]
fn mastery_progress_and_notice() {
    let th = [100, 300, 600, 1000];
    let p = progress(0, &th);
    assert_eq!((p.level, p.next, p.percent()), (1, Some((0, 100)), Some(0)));
    assert_eq!(progress(50, &th).percent(), Some(50));
    let p = progress(100, &th);
    assert_eq!((p.level, p.next), (2, Some((0, 200))));
    let p = progress(250, &th);
    assert_eq!(
        (p.level, p.next, p.percent()),
        (2, Some((150, 200)), Some(75))
    );
    let p = progress(999, &th);
    assert_eq!(
        (p.level, p.next, p.percent()),
        (4, Some((399, 400)), Some(99))
    );
    let p = progress(1000, &th);
    assert_eq!((p.level, p.next, p.percent()), (5, None, None));
    assert_eq!(progress(9999, &th).level, MAX_LEVEL);
    assert_eq!(progress(100, &[10, 20]).level, 3);
    assert_eq!(level_up_notice(1, 2), Some(2));
    assert_eq!((level_up_notice(2, 2), level_up_notice(3, 2)), (None, None));
    assert_eq!(entry("base:ui_mastery_progress")["fields"]["popup"], false);
}
