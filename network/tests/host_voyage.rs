//! 照实际开服的样子走一遍远行：`mw-network host 世界目录` 起真的服务端进程，账号注册后
//! 到离世界出生点很远的远行舱起航，在现生成的远外域落地、返航，货运的矿到家，停服后核对存档。

use anyhow::{Context, Result};
use mw_mod_containers::Containers;
use mw_network::{
    authority::{
        accounts_api::{Kind, Request},
        LiveClient,
    },
    trust::Trust,
    Mode,
};
use mw_runtime::{resolve_packs, SavedPacks, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::OpId;
use mw_voyage::capsule::{self, CONSOLE};
use mw_voyage::structures::{port_layout, CARGO_CONSOLE};
use mw_world::{ChunkPos, Registry};
use mw_worldgen::dimension::DimensionId;
use mw_worldgen::versioning::{write_pin, GeneratorPin};
use std::io::{BufRead as _, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[allow(dead_code)]
mod voyage_support;
use voyage_support::*;

/// 远行舱离世界出生点 25 个区块，远超过视距。
const SHIFT: i32 = 400;

fn shifted(at: [i32; 3]) -> [i32; 3] {
    [at[0] + SHIFT, at[1], at[2]]
}

/// 出生点和远处各一块平地；远处搭好远行舱和装着焦炭的箱子。返回方块表。
fn make_world(dir: &Path) -> Result<Registry> {
    // 和单机新建世界开的玩法包一样。
    let manifests: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| !["culture", "research"].contains(&m.id))
        .collect();
    let plan = resolve_packs(ENGINE_VERSION, &manifests)
        .map_err(|e| anyhow::anyhow!("pack plan: {e:?}"))?;
    let mut blocks = Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(anyhow::Error::msg)?;
    }
    mw_voyage::blocks::register_blocks(&mut blocks).map_err(anyhow::Error::msg)?;
    let mut meta = WorldMeta {
        seed: 123,
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    write_pin(&mut meta.records, &GeneratorPin::default());
    let packs = SavedPacks::from_plan(&plan).encode_text();
    meta.records.insert(SAVED_PACKS_RECORD_KEY.into(), packs);

    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    let spawn = floored(&blocks);
    let mut site = floored(&blocks);
    for (o, name) in capsule::layout() {
        put(&mut site, &blocks, add(AT, o), name);
    }
    put(&mut site, &blocks, AT, CONSOLE);
    put(&mut site, &blocks, CHEST, "base:chest");
    store.put(HOME, &spawn);
    // 去远行舱路上的几个落脚点。
    for x in (1..4).map(|i| SHIFT * i / 4) {
        store.put(ChunkPos::new(x / 16, 0, 0), &spawn);
    }
    store.put(ChunkPos::new(SHIFT / 16, 0, 0), &site);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(mw_runtime::WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    let chests = fuel_chest(shifted(CHEST))?.encode();
    store.write_state("chests", &chests.map_err(anyhow::Error::msg)?)?;
    // 一舱矿 8 秒后到；下一次发射还很远。
    store.write_state("authority-voyage", &voyage_record(shifted(AT), 712_000))?;
    // 外域里早就搭好的发射台，在地下深处那一块里，不碍着落脚处。
    let mut port = floored(&blocks);
    for (o, name) in port_layout() {
        put(&mut port, &blocks, add(PORT, o), name);
    }
    put(&mut port, &blocks, PORT, CARGO_CONSOLE);
    let far = DimensionId::parse(mw_voyage::FAR_DIMENSION).map_err(anyhow::Error::msg)?;
    store.in_dimension(&far.file_slug(), |s| s.put(HOME, &port));
    store.flush()?;
    Ok(blocks)
}

/// 真的服务端进程；丢掉时杀掉，不留在后台。
struct Host(Child);

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// 起 `host` 并等它报出监听地址和公钥指纹。
fn host(world: &Path, stop: &Path) -> Result<(Host, LiveClientArgs)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-network"))
        .arg("host")
        .arg(world)
        .args(["--listen", "127.0.0.1:0", "--admin", "boss", "--stop-file"])
        .arg(stop)
        .stdout(Stdio::piped())
        .spawn()?;
    let out = BufReader::new(child.stdout.take().context("stdout")?);
    let host = Host(child);
    let mut lines = out.lines();
    let ready = loop {
        let line = lines.next().context("服务端没开起来就退了")??;
        if let Some(rest) = line.strip_prefix("READY ") {
            break rest.to_owned();
        }
    };
    // 之后的输出读走丢掉，免得管道写满卡住服务端。
    std::thread::spawn(move || lines.for_each(drop));
    let fields: Vec<_> = ready.split(' ').collect();
    let addr = fields[0].parse()?;
    Ok((host, (addr, fields[3].to_owned())))
}

type LiveClientArgs = (std::net::SocketAddr, String);

#[tokio::test(flavor = "multi_thread")]
async fn a_hosted_world_supports_the_whole_voyage() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let (world, stop) = (tmp.path().join("world"), tmp.path().join("stop"));
    let blocks = make_world(&world)?;
    let (mut server, (addr, pin)) = host(&world, &stop)?;
    let trust = Trust::Pinned(pin);
    let account = Request {
        kind: Kind::Register,
        name: "boss",
        password: "secret-1",
        invite: "",
    };
    let anonymous = LiveClient::new(addr, trust.clone(), [1; 32]);
    let session = anonymous
        .authenticate(Mode::Tcp, &account)
        .await
        .context("register")??;
    let c = LiveClient::new(addr, trust, session.token);
    join(&c).await?;
    // 走到远处的远行舱旁。
    let stand = [0.0, 1.0, 0.5];
    // 一次只能传到看得见的区块，分几跳过去。
    for (op, x) in (20..).zip((1..=4).map(|i| f64::from(SHIFT * i / 4) + 0.5)) {
        let chunk = ChunkPos::new((x as i32).div_euclid(16), 0, 0);
        c.prepare_chunk(Mode::Tcp, chunk).await.context("prepare")?;
        let tp = format!("/tp {x} {} {}", stand[1], stand[2]);
        c.submit_server_command(Mode::Tcp, OpId(op), &tp)
            .await
            .context("tp")?;
    }
    c.submit_server_command(Mode::Tcp, OpId(2), "/give coke 100")
        .await?;
    // 传送后仍在场，直接问位置，不重新入场。
    let start = c.fetch_spawn(Mode::Tcp).await?.feet;
    assert_eq!(start[0].floor() as i32, SHIFT, "站在远行舱旁");

    assert!(right_click(&c, 3, shifted(AT)).await, "起航");
    let away = join(&c).await?;
    assert_eq!(count(&c, "coke").await?, 20, "往返 160 份");
    assert!(away[0].abs() < 16.0, "落在远外域出生处：{away:?}");
    // 信标立在落点右边两格，地面高低由现生成的地形定。
    let beacon_y = away[1].floor() as i32;
    let mut back = false;
    for (op, dy) in (10..).zip([0, -1, 1, -2, 2, -3, 3]) {
        let at = [
            away[0].floor() as i32 + 2,
            beacon_y + dy,
            away[2].floor() as i32,
        ];
        if right_click(&c, op, at).await {
            back = true;
            break;
        }
    }
    assert!(back, "右键信标返航，落点 {away:?}");
    let home = join(&c).await?;
    assert_eq!(home, start);

    // 等那一舱到家，再停服。
    tokio::time::sleep(Duration::from_secs(10)).await;
    std::fs::write(&stop, "")?;
    let deadline = Instant::now() + Duration::from_secs(30);
    while server.0.try_wait()?.is_none() {
        assert!(Instant::now() < deadline, "停服超时");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let mut store = DirStore::open_readonly(&world, &blocks)?;
    let bytes =
        mw_save::paged_entries::read_records(&mut store, "chests", &mut Default::default())?
            .context("chests")?;
    let reg = Arc::new(items()?);
    let all = Containers::decode(&bytes, reg.clone()).map_err(anyhow::Error::msg)?;
    let chest = all.get(shifted(CHEST)).context("chest")?;
    let held = |name: &str| chest.count_of(reg.id(name).expect("item").0);
    assert_eq!(held("ore_tungsten"), 300, "矿到家");
    Ok(())
}
