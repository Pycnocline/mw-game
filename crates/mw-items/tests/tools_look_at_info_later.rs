//! 准星信息与图鉴后期组玩法验收：读分片，驱动 `tools_look_at_info_later` 公开接口。
//! 期望值由说明列手工推导。

use mw_items::tools_look_at_info_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let shard = read("shards/tools-look-at-info-later/shard.json");
    let plan = read("shard-plan.json");
    let want: BTreeSet<String> = plan["tools-look-at-info-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let got: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
    assert_eq!(want.len(), 8);
    let glasses = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "base:holo_glasses")
        .unwrap();
    assert_eq!(glasses["tier"], 3);
    assert_eq!(glasses["fields"]["opens_container"], false);
}

fn drops() -> Vec<DropEntry> {
    let d = |item: &str, p, c| DropEntry {
        item: item.into(),
        per_mille: p,
        condition: c,
    };
    vec![
        d("hide", 800, DropCondition::Always),
        d("tusk", 100, DropCondition::Region("marsh".into())),
        d("glow", 50, DropCondition::NightOnly),
    ]
}

#[test]
fn mob_drops_unlock_after_first_kill_and_show_conditions() {
    assert!(drop_page(0, &drops(), "marsh", true).is_none());
    let rows = drop_page(1, &drops(), "marsh", false).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].entry.per_mille, 800);
    let active: Vec<bool> = rows.iter().map(|r| r.active).collect();
    assert_eq!(active, [true, true, false]);
    let rows = drop_page(5, &drops(), "hills", true).unwrap();
    let active: Vec<bool> = rows.iter().map(|r| r.active).collect();
    assert_eq!(active, [true, false, true]);
}

#[test]
fn bestiary_records_seen_and_defeated_without_stats() {
    const { assert!(!BESTIARY_GRANTS_STATS) };
    let mut b = Bestiary::default();
    b.meet("wolf", Some("white"), &["swift"]);
    b.meet("wolf", Some("black"), &["swift", "pack"]);
    b.meet("bat", None, &[]);
    assert_eq!(b.progress(), (2, 0));
    let v = b.open("wolf").unwrap();
    assert_eq!(v.kills, 0);
    assert!(!v.drops_visible);
    assert_eq!(v.variants, ["black", "white"]);
    assert_eq!(v.traits, ["pack", "swift"]);
    b.defeat("wolf");
    b.defeat("wolf");
    b.defeat("elk");
    assert_eq!(b.progress(), (3, 2));
    assert_eq!(b.listed(), ["bat", "elk", "wolf"]);
    assert_eq!(b.open("wolf").unwrap().kills, 2);
    assert!(b.open("wolf").unwrap().drops_visible);
    assert!(b.open("dragon").is_none());
}

#[test]
fn look_harvest_reports_qualification() {
    assert_eq!(
        harvest_check("pick", 2, Some(("pick", 3))),
        HarvestCheck::Qualified
    );
    assert_eq!(
        harvest_check("pick", 2, Some(("pick", 2))),
        HarvestCheck::Qualified
    );
    assert_eq!(
        harvest_check("pick", 3, Some(("pick", 2))),
        HarvestCheck::TierTooLow { need: 3, have: 2 }
    );
    assert_eq!(
        harvest_check("axe", 1, Some(("pick", 5))),
        HarvestCheck::WrongClass
    );
    assert_eq!(harvest_check("pick", 1, None), HarvestCheck::NoTool);
}

#[test]
fn look_machine_shows_progress_energy_and_missing() {
    let s = MachineState {
        progress: 30,
        total: 120,
        energy: 500,
        energy_cap: 2000,
        faces: vec![FaceIo::Input, FaceIo::Output, FaceIo::Input, FaceIo::Output],
        inputs: vec![
            ("ore".into(), 1, 3),
            ("flux".into(), 2, 2),
            ("coal".into(), 0, 4),
        ],
    };
    let l = machine_line(&s);
    assert_eq!(l.progress_per_mille, 250);
    assert_eq!(l.energy_per_mille, 250);
    assert_eq!(l.missing, [("ore".to_owned(), 2), ("coal".to_owned(), 4)]);
    assert_eq!(l.input_faces, [0, 2]);
    assert_eq!(l.output_faces, [1, 3]);
    let idle = machine_line(&MachineState::default());
    assert_eq!((idle.progress_per_mille, idle.energy_per_mille), (0, 0));
    assert!(idle.missing.is_empty());
}

#[test]
fn look_growth_counts_remaining_ticks() {
    // 4 个阶段（0..=3），每阶段 100 刻；阶段 1 已过 30 刻：剩 (3-1)*100-30 = 170。
    let g = growth_view(1, 4, 100, 30);
    assert_eq!((g.stage, g.remaining_ticks, g.mature), (1, 170, false));
    let g = growth_view(2, 4, 100, 99);
    assert_eq!(g.remaining_ticks, 1); // (3-2)*100-99
    let g = growth_view(3, 4, 100, 0);
    assert_eq!((g.remaining_ticks, g.mature), (0, true));
    let g = growth_view(9, 4, 100, 0);
    assert_eq!((g.stage, g.mature), (3, true));
}

#[test]
fn look_owner_shows_lock_and_access() {
    let m = ["bob"];
    assert_eq!(owner_line(None, false, "x", &m).access, Access::Free);
    assert_eq!(
        owner_line(Some("amy"), true, "amy", &m).access,
        Access::Owner
    );
    assert_eq!(
        owner_line(Some("amy"), true, "bob", &m).access,
        Access::Member
    );
    assert_eq!(
        owner_line(Some("amy"), true, "cat", &m).access,
        Access::Denied
    );
    let l = owner_line(Some("amy"), false, "cat", &m);
    assert_eq!(l.access, Access::Guest);
    assert_eq!((l.owner.as_deref(), l.locked), (Some("amy"), false));
}

#[test]
fn look_layout_drags_scales_and_roundtrips() {
    let mut l = LookLayout::new(500, 100, 50, 200);
    assert_eq!(l.scale, 100);
    l.drag(-700, 30);
    assert_eq!((l.x, l.y), (0, 130));
    l.drag(2000, 0);
    assert_eq!(l.x, 1000);
    l.set_scale(300);
    assert_eq!(l.scale, 200);
    l.set_scale(10);
    assert_eq!(l.scale, 50);
    l.set_scale(150);
    let back = LookLayout::from_line(&l.to_line(), 50, 200).unwrap();
    assert_eq!(back, l);
    assert!(LookLayout::from_line("1,2", 50, 200).is_none());
    assert!(LookLayout::from_line("1,2,3,4", 50, 200).is_none());
}

#[test]
fn holo_glasses_are_read_only_and_hide_counts_when_locked() {
    const { assert!(!HOLO_OPENS_CONTAINER) };
    let c = [("iron", 5), ("coal", 3), ("iron", 2), ("junk", 0)];
    assert!(holo_view(false, &c, false).is_none());
    let v = holo_view(true, &c, false).unwrap();
    assert_eq!(v.lines, [("coal".to_owned(), 3), ("iron".to_owned(), 7)]);
    assert!(!v.kinds_only);
    let v = holo_view(true, &c, true).unwrap();
    assert_eq!(v.lines, [("coal".to_owned(), 0), ("iron".to_owned(), 0)]);
    assert!(v.kinds_only);
}
