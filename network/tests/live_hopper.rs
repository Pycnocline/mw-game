//! 服务端漏斗：按游戏时间搬运，落盘和重启后件数守恒。

use anyhow::Result;
use mw_items::ItemStack;
use mw_mod_containers::{Burn, Chest};
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_session::PlayerId;
use std::time::Duration;

#[allow(dead_code)]
mod support;
use support::chests::{held, items, make_save_placed, seeded, stored, CHEST};
use support::POS;

/// 箱子正上方的漏斗。
const HOPPER: [i32; 3] = [3, 2, 0];

#[tokio::test]
async fn hopper_feeds_the_chest_below_and_survives_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut all = seeded();
    let mut slots = vec![None; 5];
    slots[0] = Some(ItemStack::new(items().id("sand").unwrap(), 30));
    all.insert(HOPPER, Chest::from_slots(slots, items()));
    let bytes = all.encode().unwrap();
    let blocks = make_save_placed(&dir, Some(&bytes), &[], &[(HOPPER, "base:hopper_floor")])?;

    let open = || -> Result<_> {
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&[41; 32]), PlayerId(7), 1, POS)?;
        AuthorityService::open(AuthorityConfig::new(&dir, grants))
    };
    let counts = || -> Result<(u32, u32)> {
        let all = stored(&dir, &blocks)?;
        Ok((
            held(&all, HOPPER, "sand").unwrap_or(0),
            held(&all, CHEST, "sand").unwrap_or(0),
        ))
    };
    let auth = open()?;
    for _ in 0..100 {
        auth.tick()?;
    }
    auth.save_at_boundary(&dir)?;
    let (left, below) = counts()?;
    assert_eq!(left + below, 34, "{left} + {below}");
    assert!(below > 4 && left < 30, "{left} {below}");
    drop(auth);
    tokio::time::sleep(Duration::from_millis(300)).await;

    let auth = open()?;
    for _ in 0..1000 {
        auth.tick()?;
    }
    auth.save_at_boundary(&dir)?;
    assert_eq!(counts()?, (0, 34));
    Ok(())
}

/// 熔炉在漏斗上方：烧好的成品按游戏时间落进下面的箱子。
#[tokio::test]
async fn hopper_takes_smelted_output_from_a_furnace() -> Result<()> {
    const FURNACE: [i32; 3] = [4, 2, 0];
    const UNDER: [i32; 3] = [4, 1, 0];
    const BOX: [i32; 3] = [4, 0, 0];
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let reg = items();
    let stack = |name: &str, n| Some(ItemStack::new(reg.id(name).unwrap(), n));
    let mut all = seeded();
    all.insert(UNDER, Chest::from_slots(vec![None; 5], reg.clone()));
    all.insert(BOX, Chest::from_slots(vec![None; 27], reg.clone()));
    let slots = vec![stack("sand", 2), None, stack("coal", 1), None];
    all.insert(FURNACE, Chest::furnace(slots, Burn::default(), reg.clone()));
    let blocks = make_save_placed(
        &dir,
        Some(&all.encode().unwrap()),
        &[],
        &[
            (FURNACE, "base:furnace"),
            (UNDER, "base:hopper_floor"),
            (BOX, "base:chest"),
        ],
    )?;
    let mut store = DirStore::open(&dir, &blocks)?;
    store.write_state("furnaces", &all.encode_furnaces().unwrap())?;
    store.flush()?;
    drop(store);

    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&[41; 32]), PlayerId(7), 1, POS)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    for _ in 0..600 {
        auth.tick()?;
    }
    auth.save_at_boundary(&dir)?;
    assert_eq!(held(&stored(&dir, &blocks)?, BOX, "glass"), Some(2));
    Ok(())
}

/// 信号线接着开着的拉杆：漏斗停住，一件也不搬，重启后也一样。
#[tokio::test]
async fn a_powered_hopper_moves_nothing() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut all = seeded();
    let mut slots = vec![None; 5];
    slots[0] = Some(ItemStack::new(items().id("sand").unwrap(), 30));
    all.insert(HOPPER, Chest::from_slots(slots, items()));
    let bytes = all.encode().unwrap();
    let placed = [
        (HOPPER, "base:hopper_floor"),
        ([4, 2, 0], "base:signal_wire"),
        // 拉杆要有东西托着。
        ([5, 1, 0], "base:stone"),
        ([5, 2, 0], "base:lever_on"),
    ];
    let blocks = make_save_placed(&dir, Some(&bytes), &[], &placed)?;
    let mut left = 30;
    for round in 0..2 {
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&[41; 32]), PlayerId(7), 1, POS)?;
        let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
        for _ in 0..200 {
            auth.tick()?;
        }
        auth.save_at_boundary(&dir)?;
        let now = held(&stored(&dir, &blocks)?, HOPPER, "sand").unwrap_or(0);
        // 开服头一次搬运时电路可能还没走到第一步。
        let slack = u32::from(round == 0);
        assert!(now + slack >= left, "第 {round} 次开服：{left} 变成 {now}");
        left = now;
        drop(auth);
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Ok(())
}

/// 旁边的拉杆接通着开服：合成器收到一次信号做一份，下面的漏斗把成品送进箱子。
#[tokio::test]
async fn powered_crafter_crafts_once_and_the_hopper_takes_it() -> Result<()> {
    const CRAFTER: [i32; 3] = [4, 2, 0];
    const UNDER: [i32; 3] = [4, 1, 0];
    const BOX: [i32; 3] = [4, 0, 0];
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let reg = items();
    let mut all = seeded();
    let mut slots = vec![None; 10];
    slots[0] = Some(ItemStack::new(reg.id("log").unwrap(), 3));
    all.insert(CRAFTER, Chest::from_slots(slots, reg.clone()));
    all.insert(UNDER, Chest::from_slots(vec![None; 5], reg.clone()));
    all.insert(BOX, Chest::from_slots(vec![None; 27], reg.clone()));
    let blocks = make_save_placed(
        &dir,
        Some(&all.encode().unwrap()),
        &[],
        &[
            (CRAFTER, "base:crafter"),
            (UNDER, "base:hopper_floor"),
            (BOX, "base:chest"),
            ([4, 3, 0], "base:lever_on"),
        ],
    )?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&[41; 32]), PlayerId(7), 1, POS)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    for _ in 0..300 {
        auth.tick()?;
    }
    auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(held(&all, CRAFTER, "log"), Some(2));
    assert_eq!(held(&all, BOX, "plank"), Some(4));
    Ok(())
}
