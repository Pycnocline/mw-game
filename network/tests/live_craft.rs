//! 联机合成、清合成格、丢出、创造取物与带朝向的放置：经线协议命令，规则与单机同一份。
//! 期望值按基础沙盒数据手推：一根原木合成四块木板；火把按放置环境选变体（立在地面是 `_floor`，
//! 不带环境按手持方块原样放，即 `_north`）；创造取满一组按物品堆叠上限。
//! 被拒的命令不改状态，同一操作号重放仍被拒；日志重放后合成格与光标与崩溃前一致。

use anyhow::Result;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_network::{
    authority::{AuthorityCommand, CommandReceipt, LOOK_NONE},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::craft::{make_save, player_on_disk, seed_player, stack, PILLAR};
use support::death::{crash, Up};
use support::give;
use support::life::{block_on_disk, find, grants, start_with};

fn items() -> ItemRegistry {
    mw_sandbox::builtin().unwrap().0
}

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    Ok(start_with(dir, id, grants(false)?, |_| ()).await?.0)
}

async fn send(u: &Up, op: u64, cmd: AuthorityCommand) -> Result<CommandReceipt> {
    Ok(u.client.submit_command(Mode::Tcp, OpId(op), &cmd).await?.1)
}

/// 服务端权威背包（当前模式）的修订与内容。
async fn inv(u: &Up) -> Result<(u64, PlayerInv)> {
    let (_, snap) = u.client.fetch_inventory(Mode::Tcp).await?;
    Ok((
        snap.revision,
        mw_player_store::decode_inv(&items(), &snap.data)?,
    ))
}

fn craft(dim: u8, mode: u8) -> AuthorityCommand {
    AuthorityCommand::Craft { dim, mode }
}

fn log_in_grid(items: &ItemRegistry, state: &mut mw_player_store::PlayerState) {
    state.survival.grid.set(0, Some(stack(items, "log", 1)));
}

#[tokio::test]
async fn crafting_over_the_wire_from_a_grid_filled_by_section_clicks() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |_, _| ())?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u.client, 1, "log", 1).await?;
    let (slot, total) = find(&u.client, "log").await?;
    assert_eq!(total, 1);
    // 拿起这根原木，放进合成格第 0 格（选区 4）。
    let inv_click = |kind, slot, slot2| AuthorityCommand::Inv {
        kind,
        slot,
        slot2,
        button: 0,
        expect_rev: 0,
    };
    send(&u, 2, inv_click(0, slot.unwrap(), 0)).await?;
    send(&u, 3, inv_click(4, 0, 4)).await?;
    assert_eq!(inv(&u).await?.1.cursor.held(), None);

    let made = send(&u, 4, craft(2, 0)).await?;
    let (rev, now) = inv(&u).await?;
    assert_eq!(now.cursor.held(), Some(stack(&items(), "plank", 4)));
    assert_eq!(rev, made.revision);
    // 同一操作号重试：原回执，不会再做一次。
    assert_eq!(send(&u, 4, craft(2, 0)).await?, made);
    assert_eq!(inv(&u).await?.1.cursor.held().map(|s| s.count), Some(4));

    // 格已空：再做一次被拒，同号重放仍被拒。
    assert!(send(&u, 5, craft(2, 0)).await.is_err());
    assert!(send(&u, 5, craft(2, 0)).await.is_err());

    // 关窗：光标上的木板退回背包；再清一次没有东西可退，仍算成功，修订不变。
    let cleared = send(&u, 6, AuthorityCommand::GridClear).await?;
    assert_eq!(cleared.revision, made.revision + 1);
    let (_, back) = inv(&u).await?;
    assert_eq!(back.cursor.held(), None);
    assert_eq!(find(&u.client, "plank").await?.1, 4);
    assert_eq!(send(&u, 7, AuthorityCommand::GridClear).await?, cleared);
    u.auth.save_at_boundary(&dir)?;
    let disk = player_on_disk(&dir, &blocks)?;
    assert!(disk.survival.grid.slots().iter().all(Option::is_none));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_rejected_craft_changes_nothing_and_a_crash_replays_a_good_one() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    // 没有配方匹配（格里是莓果）、边长不合法：被拒，格内物品还在盘上。
    let dir = home.path().join("a");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.grid.set(0, Some(stack(reg, "berry", 1)));
    })?;
    let u = up(&dir, &id).await?;
    for (op, cmd) in [(1, craft(2, 0)), (2, craft(4, 0)), (3, craft(2, 9))] {
        assert!(send(&u, op, cmd.clone()).await.is_err());
        assert!(send(&u, op, cmd).await.is_err(), "同号重放仍被拒");
    }
    assert_eq!(inv(&u).await?.1.cursor.held(), None);
    u.auth.save_at_boundary(&dir)?;
    let disk = player_on_disk(&dir, &blocks)?;
    assert_eq!(disk.survival.grid.get(0), Some(stack(&items(), "berry", 1)));
    u.handle.abort();

    // 合成后不存盘就崩溃：重启由日志重放，木板在光标上、格已空。
    let dir = home.path().join("b");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, log_in_grid)?;
    let u = up(&dir, &id).await?;
    let made = send(&u, 1, craft(2, 0)).await?;
    crash(u).await;
    let u = up(&dir, &id).await?;
    let (_, now) = inv(&u).await?;
    assert_eq!(now.cursor.held(), Some(stack(&items(), "plank", 4)));
    assert_eq!(send(&u, 1, craft(2, 0)).await?, made, "回执跟着日志回来");
    u.auth.save_at_boundary(&dir)?;
    let disk = player_on_disk(&dir, &blocks)?;
    assert!(disk.survival.grid.slots().iter().all(Option::is_none));
    assert_eq!(
        disk.survival.cursor.held(),
        Some(stack(&items(), "plank", 4))
    );
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn palette_works_only_in_creative_mode() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let plank = items().id("plank").unwrap().0;
    let take = AuthorityCommand::Palette {
        item: plank,
        button: 4,
    };

    let dir = home.path().join("survival");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |_, _| ())?;
    let u = up(&dir, &id).await?;
    assert!(send(&u, 1, take.clone()).await.is_err());
    assert!(send(&u, 1, take.clone()).await.is_err(), "同号重放仍被拒");
    assert_eq!(inv(&u).await?.1.cursor.held(), None);
    u.handle.abort();

    let dir = home.path().join("creative");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |_, s| {
        s.mode = mw_player_store::Mode::Creative
    })?;
    let u = up(&dir, &id).await?;
    let got = send(&u, 1, take.clone()).await?;
    let reg = items();
    let full = reg.max_stack(reg.id("plank").unwrap());
    assert_eq!(
        inv(&u).await?.1.cursor.held(),
        Some(ItemStack::new(reg.id("plank").unwrap(), full))
    );
    assert_eq!(send(&u, 1, take).await?, got, "同号重放回原回执");
    // 垃圾格清掉光标；物品序号越界被拒。
    send(&u, 2, AuthorityCommand::Palette { item: 0, button: 3 }).await?;
    assert_eq!(inv(&u).await?.1.cursor.held(), None);
    let bad = AuthorityCommand::Palette {
        item: u32::MAX,
        button: 0,
    };
    assert!(send(&u, 3, bad).await.is_err());
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn throw_takes_from_the_held_slot_once_and_rejects_more_than_held() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(0, Some(stack(reg, "berry", 3)));
    })?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let aim = mw_actions::encode_aim(0.0, 0.0);
    let throw = |count| AuthorityCommand::Throw {
        from: 0,
        count,
        aim,
    };
    let first = send(&u, 1, throw(1)).await?;
    assert_eq!(find(&u.client, "berry").await?.1, 2);
    assert_eq!(send(&u, 1, throw(1)).await?, first, "同号重放不再丢一次");
    assert_eq!(find(&u.client, "berry").await?.1, 2);
    assert!(send(&u, 2, throw(3)).await.is_err(), "只剩两件");
    assert!(send(&u, 3, throw(0)).await.is_err());
    assert_eq!(find(&u.client, "berry").await?.1, 2);
    send(&u, 4, throw(2)).await?;
    assert_eq!(find(&u.client, "berry").await?.1, 0);
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn use_with_a_look_picks_the_state_variant_and_without_one_places_the_held_block(
) -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_player(&dir, &blocks, |reg, s| {
        s.survival.inv.set(0, Some(stack(reg, "torch", 3)));
    })?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let place = |at: [i32; 3], face, look| AuthorityCommand::Use {
        pos: at,
        face,
        hand: 0,
        look,
        expect_chunk_rev: 0,
    };
    // 点在石柱朝向玩家的 -x 侧面（面 1）：贴在柱子上，柱子在它的东侧，是火把族的 `_east`。
    send(&u, 1, place(PILLAR, 1, 0)).await?;
    // 点在 -z 侧（面 5），不带环境：手持方块原样放，火把物品对应的是 `_floor`。
    send(&u, 2, place(PILLAR, 5, LOOK_NONE)).await?;
    // 垂直视线字段为 3 的编码不合法：整条拒绝，不扣料。
    assert!(send(&u, 3, place(PILLAR, 2, 0b1100)).await.is_err());
    assert_eq!(find(&u.client, "torch").await?.1, 1);
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(block_on_disk(&dir, &blocks, [3, 1, 3])?, "base:torch_east");
    assert_eq!(block_on_disk(&dir, &blocks, [4, 1, 2])?, "base:torch_floor");
    assert_eq!(block_on_disk(&dir, &blocks, [4, 2, 3])?, "base:air");
    u.handle.abort();
    Ok(())
}
