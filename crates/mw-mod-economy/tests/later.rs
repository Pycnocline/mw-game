//! 后期规则（钱包与周期限购、搜索收藏与任务门槛、后期任务、奖励袋分级）经 EconomySystem 命令走通。
use mw_mod_economy::EconomySystem;
use mw_runtime::System;

const DAY: u64 = 1_200_000;

fn run(s: &mut EconomySystem, who: u64, now: u64, cmd: &str) -> Result<Vec<u8>, String> {
    s.command_as(who, now, cmd.as_bytes())
}
fn ok(s: &mut EconomySystem, who: u64, now: u64, cmd: &str) -> Vec<u8> {
    run(s, who, now, cmd).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}
fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())
}
fn coins(s: &EconomySystem, p: u64) -> u64 {
    s.snapshot().players[&p].coins
}

fn funded() -> EconomySystem {
    let mut s = EconomySystem::empty();
    ok(&mut s, 0, 0, "stage_set 1 2");
    ok(&mut s, 0, 0, "reward 1 1");
    ok(&mut s, 0, 0, "reward 1 1");
    s
}

#[test]
fn wallet_choice_and_scaled_daily_limit() {
    let mut s = funded();
    ok(&mut s, 0, 0, "team_credit 30");
    ok(&mut s, 0, 0, "online 2");
    // 星标奖励 5 工分两次得 10；队伍 30。wire 单价 3、每日 2 次、每次 32 个。
    assert_eq!(word(&ok(&mut s, 1, 0, "wallet_toggle"), 0), 1);
    // 在线 2 人，上限 2 * 2 = 4 次，共 12 工分，从队伍钱包扣：30 - 12 = 18。
    assert_eq!(word(&ok(&mut s, 1, 0, "buy wire 4"), 0), 128);
    assert_eq!((coins(&s, 1), s.snapshot().team_coins), (10, 18));
    assert!(run(&mut s, 1, 0, "buy wire 1").is_err());
    ok(&mut s, 1, 0, "wallet_toggle");
    assert!(run(&mut s, 1, 0, "buy wire 1").is_err());
    // 下一游戏日限额重置，个人钱包买 3 次共 9 工分：10 - 9 = 1。
    ok(&mut s, 1, DAY, "buy wire 3");
    assert_eq!((coins(&s, 1), s.snapshot().team_coins), (1, 18));
    assert_eq!(s.snapshot().players[&1].inbox["wire"], 128 + 96);
}

#[test]
fn deposit_moves_between_wallets_and_fails_cleanly() {
    let mut s = funded();
    ok(&mut s, 1, 0, "wallet_deposit personal team 4");
    assert_eq!((coins(&s, 1), s.snapshot().team_coins), (6, 4));
    assert!(run(&mut s, 1, 0, "wallet_deposit personal team 7").is_err());
    ok(&mut s, 1, 0, "wallet_deposit team personal 4");
    assert_eq!((coins(&s, 1), s.snapshot().team_coins), (10, 0));
}

#[test]
fn search_favorites_and_quest_gate() {
    let mut s = funded();
    let hits = |s: &mut EconomySystem, cmd: &str| {
        let b = ok(s, 1, 0, cmd);
        word(&b, 0)
    };
    assert_eq!(hits(&mut s, "search name wi"), 1);
    assert_eq!(hits(&mut s, "search name zzz"), 0);
    assert_eq!(word(&ok(&mut s, 1, 0, "fav wire"), 0), 1);
    assert_eq!(word(&ok(&mut s, 1, 0, "fav wire"), 0), 0);
    assert!(run(&mut s, 1, 0, "fav nothing").is_err());
    assert_eq!(word(&ok(&mut s, 1, 0, "layout"), 0), 1);
    // 门槛：wire 须先完成 crusher。
    ok(&mut s, 0, 0, "gate_set wire crusher");
    assert_eq!(hits(&mut s, "search name wi"), 0);
    assert!(run(&mut s, 1, 0, "buy wire 1").is_err());
    ok(&mut s, 0, 0, "observe 1 1 place base:crusher");
    assert_eq!(hits(&mut s, "search name wi"), 1);
    ok(&mut s, 1, 0, "buy wire 1");
    assert_eq!(coins(&s, 1), 7);
}

#[test]
fn later_tasks_prereq_rewards_and_submit() {
    let mut s = EconomySystem::empty();
    // 前置未完成时挖掘不计进度。
    for i in 1..=5 {
        ok(
            &mut s,
            0,
            0,
            &format!("later_event {i} 7 break base:ore_iron"),
        );
    }
    assert_eq!(s.snapshot().later_goals["later_dig"], (0, None));
    for i in 11..=13 {
        ok(&mut s, 0, 0, &format!("later_event {i} 7 kill base:wolf"));
    }
    // 同一事件号重复提交只算一次。
    assert_eq!(
        word(&ok(&mut s, 0, 0, "later_event 13 7 kill base:wolf"), 0),
        0
    );
    assert_eq!(s.snapshot().later_goals["later_hunt"], (3, Some(7)));
    for i in 21..=25 {
        ok(
            &mut s,
            0,
            0,
            &format!("later_event {i} 8 break base:ore_iron"),
        );
    }
    assert_eq!(s.snapshot().later_goals["later_dig"], (5, Some(8)));
    // 全队一份：先到先得，再领失败；工分奖励为 3。
    ok(&mut s, 7, 0, "later_claim later_hunt");
    assert!(run(&mut s, 8, 0, "later_claim later_hunt").is_err());
    assert_eq!(coins(&s, 7), 3);
    // 任选一：须给序号；每人一份。
    assert!(run(&mut s, 7, 0, "later_claim later_dig").is_err());
    assert!(run(&mut s, 7, 0, "later_claim later_dig 2").is_err());
    ok(&mut s, 7, 0, "later_claim later_dig 1");
    ok(&mut s, 8, 0, "later_claim later_dig 0");
    assert_eq!(s.snapshot().players[&7].inbox["coal"], 4);
    assert_eq!(s.snapshot().players[&8].inbox["torch"], 2);
    // 自报任务要等任一前置完成。
    assert_eq!(word(&ok(&mut s, 7, 0, "later_confirm"), 0), 0);
    ok(&mut s, 0, 0, "later_event 31 7 tame base:horse");
    assert_eq!(word(&ok(&mut s, 7, 0, "later_confirm"), 0), 1);
    // 一键领取：配方解锁与自报任务的 1 工分；无任选一遗留。
    let b = ok(&mut s, 7, 0, "later_claim_all");
    assert_eq!((word(&b, 0), word(&b, 1)), (2, 0));
    assert!(s.snapshot().unlocked_recipes.contains("base:recipe_saddle"));
    assert_eq!(coins(&s, 7), 4);
}

#[test]
fn fluid_submit_station_and_tier_three_bag() {
    let mut s = EconomySystem::empty();
    let sub = |s: &mut EconomySystem, cmd: &str| {
        let b = ok(s, 7, 0, cmd);
        (word(&b, 0), word(&b, 1), word(&b, 2))
    };
    assert_eq!(
        sub(&mut s, "fluid_submit later_fluid base:water 600"),
        (600, 0, 0)
    );
    assert_eq!(
        sub(&mut s, "fluid_submit later_fluid base:lava 50"),
        (0, 50, 0)
    );
    assert_eq!(
        sub(&mut s, "fluid_submit later_fluid base:water 700"),
        (400, 300, 1)
    );
    assert_eq!(s.snapshot().later_goals["later_fluid"], (1000, Some(7)));
    // 奖励为三级奖励袋：序号 0，开启得 2 个同类物品（三级条目每项数量 2）。
    ok(&mut s, 7, 0, "later_claim later_fluid");
    assert_eq!(s.snapshot().players[&7].bags.iter().next(), Some(&(3, 0)));
    ok(&mut s, 7, 0, "open 3 0");
    let inbox = &s.snapshot().players[&7].inbox;
    assert_eq!(inbox.values().sum::<u32>(), 2);
    assert_eq!(inbox.len(), 1);
    // 观察台：只有目标机器的第一次工作记入任务。
    ok(&mut s, 0, 0, "station_add s1 base:lever");
    assert!(run(&mut s, 0, 0, "station_add s1 base:lever").is_err());
    assert_eq!(
        word(&ok(&mut s, 0, 0, "station_work s1 base:press 9"), 0),
        0
    );
    assert_eq!(
        word(&ok(&mut s, 0, 0, "station_work s1 base:lever 9"), 0),
        1
    );
    assert_eq!(
        word(&ok(&mut s, 0, 0, "station_work s1 base:lever 9"), 0),
        0
    );
    assert_eq!(s.snapshot().later_goals["later_lever"], (1, Some(9)));
}

#[test]
fn boost_preview_and_authority() {
    let mut s = EconomySystem::empty();
    let p = ok(&mut s, 7, 0, "bag_preview 1 0");
    // 权重 70/25/5，每组数量 1，距保底 10 次，周期 10。
    assert_eq!(
        (0..11).map(|i| word(&p, i)).collect::<Vec<_>>(),
        [70, 1, 1, 25, 1, 1, 5, 1, 1, 10, 10]
    );
    ok(&mut s, 0, 0, "bag_issue 5 7 1");
    // 强化后常见组权重减半。
    let p = ok(&mut s, 7, 0, "bag_preview 1 1");
    assert_eq!((word(&p, 0), word(&p, 3), word(&p, 6)), (35, 25, 5));
    ok(&mut s, 7, 0, "bag_boost 0");
    assert!(run(&mut s, 7, 0, "bag_boost 0").is_err());
    assert!(run(&mut s, 7, 0, "bag_boost 4").is_err());
    assert!(run(&mut s, 7, 0, "bag_preview 5 0").is_err());
    // 权限：宿主命令不接受玩家，玩家命令不接受宿主，内部事件号不可外部使用。
    assert!(run(&mut s, 7, 0, "online 3").is_err());
    assert!(run(&mut s, 0, 0, "wallet_toggle").is_err());
    assert!(run(
        &mut s,
        0,
        0,
        &format!("later_event {} 7 kill base:wolf", 1u64 << 63)
    )
    .is_err());
}

#[test]
fn later_state_survives_save_and_restore() {
    let mut s = funded();
    ok(&mut s, 0, 0, "team_credit 9");
    ok(&mut s, 0, 0, "online 3");
    ok(&mut s, 0, 0, "gate_set wire crusher");
    ok(&mut s, 0, 0, "station_add s1 base:lever");
    ok(&mut s, 0, 0, "station_work s1 base:lever 7");
    ok(&mut s, 0, 0, "later_event 1 7 kill base:wolf");
    ok(&mut s, 1, 0, "wallet_toggle");
    ok(&mut s, 1, 0, "fav wire");
    ok(&mut s, 1, 0, "layout");
    ok(&mut s, 1, 0, "later_confirm");
    ok(&mut s, 0, 0, "bag_issue 5 7 1");
    ok(&mut s, 7, 0, "bag_boost 0");
    let bytes = s.save();
    let back = s.restore(s.version(), &bytes).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.snapshot(), s.snapshot());
    // 恢复后观察台已观察过，不会再记一次；门槛与钱包选择仍然生效。
    let mut back = back;
    assert_eq!(
        word(&ok(&mut back, 0, 0, "station_work s1 base:lever 7"), 0),
        0
    );
    assert!(run(&mut back, 1, 0, "buy wire 1").is_err());
    assert!(run(&mut back, 7, 0, "bag_boost 0").is_err());
    let mut bad = bytes.clone();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
