//! 工具与装备后期规则经 `base:combat` 命令走通：变种特性、守护转敌对、掉落、守卫塔与捕兽夹。
use mw_combat::tools_base_turrets_later::Kind;
use mw_combat::tools_mob_variants_later::{Biome, Trait};
use mw_mod_combat::{CombatModule, CombatSnapshot, COMBAT_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}
fn run(w: &mut World, text: &str) -> Result<u32, String> {
    let rev = w.revision(COMBAT_ID).unwrap();
    let receipt = w
        .submit(RawCmd {
            target: COMBAT_ID.into(),
            player: 1,
            op: rev + 1,
            expected_revision: rev,
            payload: text.as_bytes().to_vec(),
        })
        .map_err(|_| text.to_string())?;
    Ok(u32::from_le_bytes(receipt.output[..4].try_into().unwrap()))
}
fn snap(w: &World) -> &CombatSnapshot {
    w.snapshot::<CombatSnapshot>().unwrap().1
}
fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut next = build(threads);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}
fn all(w: &mut World, cmds: &[&str]) {
    for c in cmds {
        run(w, c).unwrap_or_else(|e| panic!("命令失败：{e}"));
    }
}

#[test]
fn trait_and_biome_stack_on_spawn_and_survive_reload() {
    let mut w = build(1);
    all(&mut w, &["trait base:mob_wanderer armored"]);
    // 每种生物只取 1 个特性，未登记的生物与特性名都被拒绝。
    for bad in [
        "trait base:mob_wanderer giant",
        "trait base:nothing giant",
        "trait base:mob_slinger nothing",
    ] {
        assert!(run(&mut w, bad).is_err(), "{bad}");
    }
    // 游荡者档位 0，变种范围 0 至 2：档位 3 不在范围内。
    let out_of_tier = "spawn_biome 1 base:mob_wanderer_ranged 0 0 0 0 0 1000 desert 3";
    assert!(run(&mut w, out_of_tier).is_err());
    assert!(snap(&w).enemies.is_empty());
    assert_eq!(
        run(
            &mut w,
            "spawn_biome 1 base:mob_wanderer_ranged 0 0 0 0 0 1000 desert 2"
        ),
        Ok(10)
    );
    all(
        &mut w,
        &["spawn_biome 2 base:mob_wanderer 1 0 0 1 0 1000 frost 0"],
    );
    all(
        &mut w,
        &["spawn_biome 3 base:mob_slinger 2 0 0 2 0 1000 - 0"],
    );
    let e = &snap(&w).enemies;
    assert_eq!(
        (e[&1].trait_, e[&1].biome),
        (Some(Trait::Armored), Some(Biome::Desert))
    );
    assert_eq!(
        (e[&2].trait_, e[&2].biome),
        (Some(Trait::Armored), Some(Biome::Frost))
    );
    assert_eq!((e[&3].trait_, e[&3].biome), (None, None));
    let next = reload(&w, 4);
    assert_eq!(snap(&next).enemies, snap(&w).enemies);
    assert_eq!(snap(&next).later.traits, snap(&w).later.traits);
}

#[test]
fn digging_a_guarded_block_angers_only_the_matching_guard_in_range() {
    let mut w = build(1);
    all(
        &mut w,
        &[
            "guard 5 base:fauna_snow_elk 3 0 0",
            "guard 6 base:fauna_snow_elk 17 0 0",
            "guard 7 base:fauna_crystal_beetle 1 0 0",
        ],
    );
    assert!(run(&mut w, "guard 8 base:mob_wanderer 0 0 0").is_err());
    // 半径 16：编号 5（距 3）转敌对，编号 6（距 17）与不同种类的编号 7 不动。
    assert_eq!(
        run(&mut w, "dig base:specialty_frost_moss 0 0 0 1000"),
        Ok(1)
    );
    assert_eq!(run(&mut w, "dig base:stone 0 0 0 1000"), Ok(0));
    assert_eq!(run(&mut w, "angry 5 1000"), Ok(1));
    assert_eq!(run(&mut w, "angry 6 1000"), Ok(0));
    assert_eq!(run(&mut w, "angry 7 1000"), Ok(0));
    // 持续 60 秒：到 61000 毫秒恰好解除。
    assert_eq!(run(&mut w, "angry 5 60999"), Ok(1));
    assert_eq!(run(&mut w, "angry 5 61000"), Ok(0));
    let next = reload(&w, 2);
    assert_eq!(snap(&next).later.anger, snap(&w).later.anger);
}

#[test]
fn spawn_protection_lasts_ten_minutes_unless_the_player_strikes() {
    let mut w = build(1);
    all(&mut w, &["join 7 0", "join 8 0"]);
    assert!(run(&mut w, "may_target 9 0").is_err());
    assert_eq!(run(&mut w, "may_target 7 599999"), Ok(0));
    assert_eq!(run(&mut w, "may_target 7 600000"), Ok(1));
    all(&mut w, &["strike 8 100"]);
    assert_eq!(run(&mut w, "may_target 8 101"), Ok(1));
    let next = reload(&w, 2);
    assert_eq!(run(&mut { next }, "may_target 8 101"), Ok(1));
}

#[test]
fn killed_hostiles_leave_the_loot_table_of_their_zone() {
    let mut w = build(1);
    all(
        &mut w,
        &[
            "spawn_at 1 base:mob_wanderer_ranged 0 0 0 0 0 0",
            "spawn_at 2 base:mob_crawler_leap 4 0 0 1 0 0",
            "hit 1 10",
            "hit 2 10",
        ],
    );
    let loot = &snap(&w).later.loot;
    let items = |i: usize| {
        loot[i]
            .items
            .iter()
            .map(|(n, f)| (n.as_str(), *f))
            .collect::<Vec<_>>()
    };
    assert_eq!(loot.len(), 2);
    // 地表：骨与少量生皮。洞穴爬行者：另加甲壳，不含翼膜。
    assert_eq!(items(0), [("base:bone", false), ("base:hide", true)]);
    assert_eq!(
        items(1),
        [
            ("base:bone", false),
            ("base:hide", true),
            ("base:chitin", false)
        ]
    );
    assert_eq!((loot[1].entity, loot[1].pos), (2, [4, 0, 0]));
    let mut next = reload(&w, 2);
    assert_eq!(snap(&next).later.loot, snap(&w).later.loot);
    assert_eq!(run(&mut next, "take_loot"), Ok(2));
    assert!(snap(&next).later.loot.is_empty());
}

#[test]
fn rig_picks_the_nearest_listed_target_in_range_and_settles_damage() {
    let mut w = build(1);
    all(
        &mut w,
        &[
            "spawn_at 1 base:mob_wanderer 10 0 0 0 0 0",
            "spawn_at 2 base:mob_wanderer 5 0 0 1 0 0",
            "rig 0 0 0 1 1000",
            "rig_charge 0 0 0 400",
        ],
    );
    w.advance(1000).unwrap();
    // 一级塔 6 点、200 能量：最近的编号 2 先中弹。
    assert_eq!(snap(&w).enemies[&2].fighter.hp, 4);
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 10);
    assert_eq!(snap(&w).later.rigs[&[0, 0, 0]].energy(), 200);
    let mut w = reload(&w, 4);
    w.advance(1000).unwrap();
    // 第二发只扣剩余的 4 点，击倒并出货。
    assert_eq!(snap(&w).kills, 1);
    assert!(!snap(&w).enemies.contains_key(&2));
    assert_eq!(snap(&w).later.rigs[&[0, 0, 0]].energy(), 0);
    assert_eq!(snap(&w).later.loot[0].entity, 2);
    // 缺电后不再开火，编号 1 保持满血。
    w.advance(3000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 10);
    assert!(snap(&w).due_ms.is_none());
}

#[test]
fn rig_target_list_range_upgrade_and_expander_buffer() {
    let mut w = build(1);
    all(
        &mut w,
        &[
            "spawn_at 1 base:mob_crawler 20 0 0 0 0 0",
            "rig 0 0 0 1 1000",
            "rig_charge 0 0 0 200",
        ],
    );
    // 一级射程 16，距离 20 不在射程内。
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 10);
    // 射程件加 8 格后入射程；先把洞穴类别取消勾选，仍不开火。
    all(&mut w, &["rig_up 0 0 0 range", "rig_target 0 0 0 cave 0"]);
    assert!(run(&mut w, "rig_up 0 0 0 range").is_err());
    assert!(run(&mut w, "rig_target 0 0 0 player 1").is_err());
    assert_eq!(snap(&w).later.rigs[&[0, 0, 0]].range(), 24);
    assert!(!snap(&w).later.rigs[&[0, 0, 0]].targets.allows(Kind::Cave));
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 10);
    all(&mut w, &["rig_target 0 0 0 cave 1"]);
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 4);
    // 储能耗尽后，供电扩展的缓冲再发 20 次且不耗能量。
    all(&mut w, &["rig_expander 0 0 0"]);
    w.advance(1000).unwrap();
    assert!(snap(&w).enemies.is_empty());
    assert_eq!(snap(&w).later.rigs[&[0, 0, 0]].reserve(), 19);
    assert_eq!(snap(&w).later.rigs[&[0, 0, 0]].energy(), 0);
}

#[test]
fn snare_hits_a_hostile_standing_on_it_once_until_rearmed() {
    let mut w = build(1);
    all(
        &mut w,
        &["spawn_at 1 base:mob_wanderer 4 0 0 0 0 0", "snare 4 0 0"],
    );
    w.advance(1000).unwrap();
    // 捕兽夹伤害 4：满血 10 变 6，随后合拢。
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 6);
    assert!(!snap(&w).later.snares[&[4, 0, 0]].armed());
    all(&mut w, &["move 1 5 0 0", "move 1 4 0 0"]);
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 6);
    all(&mut w, &["rearm 4 0 0"]);
    w.advance(1000).unwrap();
    assert_eq!(snap(&w).enemies[&1].fighter.hp, 2);
    let next = reload(&w, 2);
    assert!(!snap(&next).later.snares[&[4, 0, 0]].armed());
}
