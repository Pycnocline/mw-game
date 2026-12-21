//! 联机熔炉：放下即建炉、窗口命令守规则、燃烧按游戏时间补算、查询与存档读写、崩溃后重放一致。

use anyhow::Result;
use mw_mod_containers::{Burn, Containers};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{DirStore, StateStore};
use mw_session::{OpId, PlayerId};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{items, make_save};
use support::{give, POS};

const A: [u8; 32] = [41; 32];
/// 放下熔炉的位置：触达内的空地。
const AT: [i32; 3] = [4, 1, 0];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(dir, grants);
    // 每刻按 1 秒游戏时间推进，熔炼几刻就能走完。
    cfg.tick_ms = 1000;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), A);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

async fn crash(up: Up) {
    up.handle.abort();
    drop(up.client);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

fn container(kind: u8, slot: u16, count: u32) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos: AT,
        kind,
        slot,
        count,
        expect_rev: 0,
    }
}

fn select(slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

/// 四格内容（物品名、件数）与燃烧状态。
type Look = (Vec<Option<(String, u32)>>, Burn);

async fn look(c: &LiveClient, mode: Mode) -> Result<Option<Look>> {
    let (_, snap) = c.fetch_container(mode, AT).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let reg = items();
    let mut all = Containers::new(reg.clone());
    all.decode_furnaces(&bytes).map_err(anyhow::Error::msg)?;
    assert_eq!(all.len(), 1, "回复只含查询的那一座熔炉");
    let furnace = all.get(AT).expect("熔炉在查询的坐标");
    let slots = furnace
        .slots()
        .iter()
        .map(|s| s.map(|s| (reg.get(s.item).key.clone(), s.count)))
        .collect();
    Ok(Some((slots, furnace.burn().cloned().unwrap())))
}

fn cell(item: &str, n: u32) -> Option<(String, u32)> {
    Some((item.to_string(), n))
}

/// 备料并放下熔炉：背包格 0 熔炉、1 煤、2 铁矿。
async fn setup(c: &LiveClient) -> Result<()> {
    give(c, 1, "furnace", 1).await?;
    give(c, 2, "coal", 2).await?;
    give(c, 3, "iron_ore", 3).await?;
    let place = AuthorityCommand::PlaceBlock {
        pos: AT,
        block: "base:furnace".into(),
    };
    c.submit_command(Mode::Tcp, OpId(1), &place).await?;
    Ok(())
}

async fn fill(c: &LiveClient, first_op: u64) -> Result<()> {
    // 煤进燃料格（2），铁矿进输入格（0）。
    c.submit_command(Mode::Tcp, OpId(first_op), &select(1))
        .await?;
    c.submit_command(Mode::Tcp, OpId(first_op + 1), &container(1, 2, 1))
        .await?;
    c.submit_command(Mode::Tcp, OpId(first_op + 2), &select(2))
        .await?;
    c.submit_command(Mode::Tcp, OpId(first_op + 3), &container(1, 0, 2))
        .await?;
    Ok(())
}

/// 推进游戏时间直到成品格有 `want` 块以上。每刻 1 秒。
async fn wait_for_ingots(up: &Up, want: u32) -> Result<Look> {
    for _ in 0..30 {
        up.auth.tick()?;
        if let Some(l) = look(&up.client, Mode::Tcp).await? {
            if l.0[3].as_ref().is_some_and(|(_, n)| *n >= want) {
                return Ok(l);
            }
        }
    }
    anyhow::bail!("等不到 {want} 块铁锭")
}

#[tokio::test]
async fn a_placed_furnace_takes_inputs_burns_with_game_time_and_gives_back_output() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    let c = &up.client;
    assert!(look(c, Mode::Tcp).await?.is_none(), "还没放下就没有容器");
    setup(c).await?;
    let (slots, burn) = look(c, Mode::Quic).await?.expect("放下即建炉");
    assert_eq!(slots, vec![None; 4]);
    assert_eq!(burn, Burn::default());
    // 规则：输出格不收放入，燃料格只收燃料。
    c.submit_command(Mode::Tcp, OpId(10), &select(2)).await?;
    assert!(c
        .submit_command(Mode::Tcp, OpId(11), &container(1, 3, 1))
        .await
        .is_err());
    assert!(c
        .submit_command(Mode::Tcp, OpId(12), &container(1, 2, 1))
        .await
        .is_err());
    fill(c, 20).await?;
    let (slots, _) = look(c, Mode::Tcp).await?.unwrap();
    assert_eq!(slots[0], cell("iron_ore", 2));
    assert_eq!(slots[2], cell("coal", 1));
    // 游戏时间走过去，两块矿熔成铁锭，燃料烧掉一份。
    let (slots, burn) = wait_for_ingots(&up, 2).await?;
    assert_eq!(slots[0], None, "矿料用完");
    assert_eq!(slots[3], cell("iron_ingot", 2));
    assert!(burn.fuel_left_ms > 0, "煤一份 32 秒，还没烧完");
    // 取出成品：背包里多出铁锭，炉里清空该格。
    let (_, took) = c
        .submit_command(Mode::Tcp, OpId(30), &container(0, 3, 2))
        .await?;
    assert!(took.revision > 0);
    assert_eq!(look(c, Mode::Tcp).await?.unwrap().0[3], None);
    up.auth.save_at_boundary(&dir)?;
    crash(up).await;
    Ok(())
}

#[tokio::test]
async fn furnace_contents_and_burn_survive_a_save_and_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    setup(&up.client).await?;
    fill(&up.client, 20).await?;
    let (slots, _) = wait_for_ingots(&up, 1).await?;
    assert_eq!(slots[3].as_ref().map(|s| s.0.as_str()), Some("iron_ingot"));
    up.auth.save_at_boundary(&dir)?;
    // 盘上有熔炉域，且记着同一座熔炉。
    let mut store = DirStore::open_readonly(&dir, &blocks)?;
    let bytes = store.read_state("furnaces")?.expect("furnaces 域");
    let mut stored = Containers::new(items());
    stored.decode_furnaces(&bytes).map_err(anyhow::Error::msg)?;
    assert!(stored.get(AT).is_some_and(|c| c.is_furnace()));
    crash(up).await;

    let up = start(&dir, &id).await?;
    let (slots, burn) = look(&up.client, Mode::Quic).await?.expect("重开后熔炉还在");
    assert!(slots[3].as_ref().is_some_and(|(k, _)| k == "iron_ingot"));
    assert!(burn.fuel_max_ms == 32_000 || burn.fuel_left_ms == 0);
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn crash_before_the_boundary_replays_furnace_commands_without_double_credit() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    let c = &up.client;
    setup(c).await?;
    fill(c, 20).await?;
    // 烧 5 秒：第一块 4 秒熔完，第二块进度 1 秒。再取走成品，这条命令记在日志里。
    for _ in 0..5 {
        up.auth.tick()?;
    }
    let (_, took) = c
        .submit_command(Mode::Tcp, OpId(30), &container(0, 3, 1))
        .await?;
    let (slots, burn) = look(c, Mode::Tcp).await?.unwrap();
    assert_eq!(
        (slots[0].clone(), slots[3].clone()),
        (cell("iron_ore", 1), None)
    );
    assert_eq!(burn.progress_ms, 1000);
    crash(up).await;

    // 没做过边界存档：熔炉与命令只在交接日志里，重放后槽位与崩溃前一致；
    // 燃烧进度从最近一次存档起算（这里没有存档），所以不会比崩溃前更靠前。
    let up = start(&dir, &id).await?;
    let c = &up.client;
    let (again, replayed) = look(c, Mode::Quic).await?.expect("重放出熔炉");
    assert_eq!(again, slots);
    assert!(replayed.progress_ms <= burn.progress_ms);
    assert!(replayed.fuel_left_ms <= burn.fuel_max_ms.max(32_000));
    // 原号重试得到同一回执，不再取一次。
    let (_, retried) = c
        .submit_command(Mode::Tcp, OpId(30), &container(0, 3, 1))
        .await?;
    assert_eq!(retried, took);
    assert_eq!(look(c, Mode::Tcp).await?.unwrap().0, slots);
    up.handle.abort();
    Ok(())
}
