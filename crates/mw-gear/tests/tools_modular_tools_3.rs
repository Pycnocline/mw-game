//! 模块化工具组玩法验收：读分片，驱动 `tools_modular_tools_3`。
//! 期望值由 Issue 说明列与既有规格样例手工推导，不取自被测实现。

use mw_gear::tools_modular_tools_3::*;
use mw_gear::{builtin, Part, Pool, Shape, ToolParts, ToolState};
use serde_json::Value;
use std::collections::BTreeSet;

fn shard() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/tools-modular-tools-3/shard.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

fn tool(shape: Shape) -> ToolState {
    ToolState::new(ToolParts {
        shape,
        blade: "steel".into(),
        handle: "wood".into(),
        binding: "bronze".into(),
    })
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: serde_json::Map<String, Value> = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../mw-content/data/shard-plan.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let want: BTreeSet<String> = plan["tools-modular-tools-3"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 52);
    assert_eq!(want, have);
}

#[test]
fn handles_cover_eight_materials_without_flint() {
    let t = builtin().unwrap();
    assert_eq!(handle_coef(&t, "flint"), None);
    // 钢刃 800 配木握柄（100%）加青铜箍件 50 = 850；钢握柄（150%）加钢箍件 100 = 1300。
    assert_eq!(handle_coef(&t, "wood"), Some(100));
    assert_eq!(handle_coef(&t, "steel"), Some(150));
    assert_eq!(binding_bonus(&t, "bronze"), Some(50));
    assert_eq!(binding_bonus(&t, "steel"), Some(100));
    assert_eq!(binding_bonus(&t, "wood"), Some(0));
    let handles = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["id"].as_str().unwrap().starts_with("base:handle_"))
        .count();
    assert_eq!(handles, 8);
    for m in t.iter() {
        let b = entry(&format!("base:binding_{}", m.key));
        assert_eq!(b["fields"]["durability_bonus"], m.binding);
        if let Some(c) = m.handle {
            let h = entry(&format!("base:handle_{}", m.key));
            assert_eq!(h["fields"]["durability_coef_pct"], c);
        }
    }
}

#[test]
fn data_matches_documented_numbers() {
    let k = entry("base:repair_kit");
    assert_eq!(k["fields"]["restore_pct"], 25);
    assert_eq!(k["fields"]["daily_limit_per_tool"], 3);
    let h: Vec<_> = (1..=3)
        .map(|i| entry(&format!("base:mod_haste_{i}"))["fields"]["efficiency_pct"].clone())
        .collect();
    assert_eq!(h, [10, 20, 30]);
    let r: Vec<_> = (1..=3)
        .map(|i| entry(&format!("base:mod_reinforce_{i}"))["fields"]["durability_pct"].clone())
        .collect();
    assert_eq!(r, [20, 35, 50]);
    assert_eq!(entry("base:mod_timber")["fields"]["max_blocks"], 64);
    assert_eq!(
        entry("base:repair_bench")["fields"]["dismantle_refund_pct"],
        50
    );
}

#[test]
fn repair_kit_restores_quarter_three_times_per_day() {
    let mut t = tool(Shape::Pickaxe);
    t.wear = 700;
    let mut ledger = KitLedger::default();
    // 最大耐久 850 的 25% 为 212.5，向下取整 212。
    assert_eq!(ledger.use_kit(1, 7, &mut t, 850), Ok(212));
    assert_eq!(ledger.use_kit(1, 7, &mut t, 850), Ok(212));
    assert_eq!(ledger.left(1, 7), 1);
    assert_eq!(ledger.use_kit(1, 7, &mut t, 850), Ok(212));
    assert_eq!(t.wear, 700 - 3 * 212);
    assert_eq!(ledger.use_kit(1, 7, &mut t, 850), Err(KitError::DailyLimit));
    // 另一把工具、次日各自计数；恢复量不超过磨损。
    let mut other = tool(Shape::Axe);
    other.wear = 100;
    assert_eq!(ledger.use_kit(2, 7, &mut other, 850), Ok(100));
    assert_eq!(ledger.use_kit(1, 8, &mut t, 850), Ok(64));
    // 没有磨损不消耗次数。
    assert_eq!(
        ledger.use_kit(1, 8, &mut t, 850),
        Err(KitError::NothingToRepair)
    );
    assert_eq!(ledger.left(1, 8), 2);
}

#[test]
fn repair_bench_refunds_half_and_repairs_in_batch() {
    assert_eq!(dismantle_refund(7), 3);
    assert_eq!(dismantle_refund(10), 5);
    // 每份恢复 850/4 = 212；磨损 300 需 2 份，磨损 200 需 1 份。
    let mut a = tool(Shape::Pickaxe);
    a.wear = 300;
    let mut b = tool(Shape::Axe);
    b.wear = 200;
    let mut tools = [(a, 850), (b, 850)];
    assert_eq!(batch_repair(&mut tools, 4), 1);
    assert_eq!((tools[0].0.wear, tools[1].0.wear), (0, 0));
}

#[test]
fn molds_required_for_metal_casting() {
    let t = builtin().unwrap();
    let mut molds = MoldSet::default();
    let mut pool = Pool::new();
    pool.melt("bronze", 3);
    let blade = PartKind::Blade(Shape::Axe);
    assert_eq!(
        molds.cast(&mut pool, "bronze", blade),
        Err(MoldError::NoMold)
    );
    assert_eq!(molds.press(blade, false), Err(MoldError::NeedWoodPart));
    assert_eq!(molds.press(blade, true), Ok(true));
    // 已有铸模，再压不耗木部件。
    assert_eq!(molds.press(blade, false), Ok(false));
    // 3 份 = 360 微份，刃部 2 份 = 240；浇一个后剩 120，不足一个刃部。
    assert_eq!(molds.cast(&mut pool, "bronze", blade), Ok(()));
    assert_eq!(pool.micro("bronze"), 120);
    assert_eq!(
        molds.cast(&mut pool, "bronze", blade),
        Err(MoldError::Insufficient)
    );
    assert_eq!(pool.micro("bronze"), 120);
    assert_eq!(
        molds.cast(&mut pool, "wood", blade),
        Err(MoldError::NotCastable)
    );
    // 刻模台：木、燧石、骨手工成形；燧石不能做握柄。
    assert_eq!(carve(&t, true, "flint", blade), Ok(()));
    assert_eq!(
        carve(&t, true, "flint", PartKind::Handle),
        Err(CarveError::NotHandle)
    );
    assert_eq!(carve(&t, true, "bone", PartKind::Handle), Ok(()));
    assert_eq!(carve(&t, false, "wood", blade), Err(CarveError::NoPattern));
    assert_eq!(
        carve(&t, true, "steel", blade),
        Err(CarveError::NotCarvable)
    );
    assert_eq!(PartKind::Blade(Shape::Hammer).part(), Part::Blade);
}

#[test]
fn mods_take_max_of_kind_and_timber_is_axe_only() {
    let base = tool(Shape::Pickaxe)
        .parts
        .stats(&builtin().unwrap())
        .unwrap();
    assert_eq!((base.efficiency, base.durability), (7, 850));
    let mut m = Mods::default();
    m.install(Mod::Haste(1), Shape::Pickaxe).unwrap();
    m.install(Mod::Haste(3), Shape::Pickaxe).unwrap();
    m.install(Mod::Reinforce(2), Shape::Pickaxe).unwrap();
    m.install(Mod::Reinforce(1), Shape::Pickaxe).unwrap();
    assert_eq!((m.haste_percent(), m.reinforce_percent()), (30, 35));
    let s = m.apply(&base);
    // 7 × 130 / 100 = 9.1 取 9；850 × 135 / 100 = 1147.5 取 1147。
    assert_eq!((s.efficiency, s.durability), (9, 1147));
    assert_eq!(
        m.install(Mod::Haste(4), Shape::Pickaxe),
        Err(ModError::BadLevel)
    );
    assert_eq!(
        m.install(Mod::Timber, Shape::Pickaxe),
        Err(ModError::AxeOnly)
    );
    assert!(!m.has_timber());
    m.install(Mod::Timber, Shape::Axe).unwrap();
    assert!(m.has_timber());
}

fn column(height: i32) -> impl Fn(Pos) -> bool {
    move |p| p.0 == 0 && p.2 == 0 && (0..mw_coord::coord(height)).contains(&p.1)
}

#[test]
fn timber_fells_connected_logs_with_cap_and_wear() {
    let mut axe = tool(Shape::Axe);
    let felled = fell_tree((0, 0, 0), column(10), &mut axe, 850);
    assert_eq!(felled.len(), 10);
    assert_eq!(axe.wear, 10);
    // 上限 64 块。
    let mut big = tool(Shape::Axe);
    assert_eq!(fell_tree((0, 0, 0), column(100), &mut big, 850).len(), 64);
    assert_eq!(big.wear, 64);
    // 不连锁到别的树：隔开的另一棵不算。
    let two = |p: Pos| column(3)(p) || (p.0 == 5 && p.2 == 0 && (0..3).contains(&p.1));
    let mut t2 = tool(Shape::Axe);
    assert_eq!(fell_tree((0, 0, 0), two, &mut t2, 850).len(), 3);
    // 起点不是原木、或耐久只剩 4 时只砍 4 块并损坏。
    assert!(fell_tree((9, 9, 9), column(3), &mut t2, 850).is_empty());
    let mut weak = tool(Shape::Axe);
    weak.wear = 846;
    assert_eq!(fell_tree((0, 0, 0), column(10), &mut weak, 850).len(), 4);
    assert!(weak.is_broken(850));
    assert!(fell_tree((0, 0, 0), column(10), &mut weak, 850).is_empty());
}
