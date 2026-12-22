//! 联机指挥台：真实客户端下令，看得到飞行机，方块被挖走，挖出的进工程仓，再用仓里的填回去；
//! 在窑的控制器前按图搭建，材料从工程仓来。

use anyhow::{anyhow, Context, Result};
use mw_command::Area;
use mw_crew::{Job, DRONE_KIND};
use mw_network::{
    authority::{AuthorityCommand, CrewOrder, LiveClient, PlayerMove, PlayerPose, WildlifeClient},
    identity::Identity,
    Mode,
};
use mw_runtime::PackManifest;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{grants, start_with};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const POST: [i32; 3] = [2, 4, 1];
const DEPOT: [i32; 3] = [4, 4, 1];
const KILN: [i32; 3] = [2, 5, 4];

/// 四层厚的泥土地，上面有指挥台；工程仓由玩家自己放。
fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    let plan = mw_runtime::PackPlan { ordered: packs() };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    for n in ["base:dirt", mw_command::POST_BLOCK, mw_crew::DEPOT_BLOCK] {
        if blocks.lookup(n).is_none() {
            blocks
                .register(BlockDef::solid(n, 1))
                .map_err(|e| anyhow!(e))?;
        }
    }
    let meta = WorldMeta {
        spawn: Some([0, 4, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let id = |name: &str| blocks.lookup(name).unwrap();
    for i in 0..16 * 16 * 4 {
        let at = LocalPos::new((i % 16) as u8, (i / 256) as u8, (i / 16 % 16) as u8);
        chunk.set(at, id("base:dirt"));
    }
    for (at, name) in [(POST, mw_command::POST_BLOCK), (KILN, "base:kiln_ctrl")] {
        let [x, y, z] = at.map(|v| v as u8);
        chunk.set(LocalPos::new(x, y, z), id(name));
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    store.flush()?;
    Ok(())
}

async fn drones(c: &LiveClient, mirror: &mut WildlifeClient) -> Result<usize> {
    c.fetch_wildlife(Mode::Tcp, mirror, &[HOME]).await?;
    let view = mirror.view().ok_or_else(|| anyhow!("no view"))?;
    Ok(view.actors.iter().filter(|a| a.kind == DRONE_KIND).count())
}

/// 指挥台和工程仓的物品在方块状态包里，配方要用到工业线的材料。
fn packs() -> Vec<PackManifest> {
    let wanted = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "blocks",
    ];
    let all = mw_packs::builtin().manifests().into_iter();
    all.filter(|m| wanted.contains(&m.id)).collect()
}

/// 发一条命令；被拒时打印服务端的说明。
async fn send(c: &LiveClient, op: u64, cmd: AuthorityCommand) -> Result<()> {
    if let Err(why) = c.submit_command(Mode::Tcp, OpId(op), &cmd).await {
        let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 32).await?;
        let said = chat.messages.last().map(|m| &m.text);
        eprintln!("第 {op} 条被拒：{said:?}");
        return Err(why);
    }
    Ok(())
}

/// 工程仓里有没有泥土。内容字节里物品按键名写。
async fn stocked(c: &LiveClient) -> Result<bool> {
    let (_, snap) = c.fetch_container(Mode::Tcp, DEPOT).await?;
    let bytes = snap.data.context("no depot")?;
    Ok(bytes.windows(4).any(|w| w == b"dirt"))
}

fn order(job: Job) -> AuthorityCommand {
    let area = Area {
        min: [8, 8],
        max: [10, 10],
    };
    AuthorityCommand::Crew {
        post: POST,
        order: CrewOrder::Work(vec![(area, job)]),
    }
}

#[tokio::test]
async fn a_client_orders_digging_and_filling_from_the_post() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |cfg| cfg.packs = packs())
        .await?
        .0;
    let c = &u.client;
    let send = |op, cmd| send(c, op, cmd);
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let walk = |sequence: u64| PlayerMove {
        lease: here.lease,
        sequence,
        pose: Some(PlayerPose {
            feet: [0.5, 4.0, 0.5],
            ..here.pose
        }),
    };
    let (_, at) = c.update_presence(Mode::Tcp, walk(1)).await?;
    assert_eq!(at.pose.feet, [0.5, 4.0, 0.5], "站到了指挥台前");
    let mut mirror = WildlifeClient::default();
    assert!(send(2, order(Job::Dig(1))).await.is_err(), "还没有工程仓");
    c.submit_server_command(Mode::Tcp, OpId(3), "/give work_depot")
        .await?;
    let block = mw_crew::DEPOT_BLOCK.to_owned();
    send(4, AuthorityCommand::PlaceBlock { pos: DEPOT, block }).await?;

    send(5, order(Job::Dig(1))).await?;
    for _ in 0..20 {
        u.auth.tick()?;
    }
    assert_eq!(drones(c, &mut mirror).await?, mw_crew::DRONES);
    c.update_presence(Mode::Tcp, walk(2)).await?;
    for _ in 0..200 {
        u.auth.tick()?;
    }
    assert_eq!(drones(c, &mut mirror).await?, 0, "收工后撤下");
    assert!(stocked(c).await?, "挖出的进了工程仓");

    // 手里拿着泥土再填回去，仓里的正好用完。
    c.submit_server_command(Mode::Tcp, OpId(6), "/give dirt")
        .await?;
    c.update_presence(Mode::Tcp, walk(3)).await?;
    send(7, order(Job::Fill(1))).await?;
    for _ in 0..240 {
        u.auth.tick()?;
    }
    assert!(!stocked(c).await?);
    u.handle.abort();
    Ok(())
}

/// 控制器处按图还缺几格；已经成形就没有清单。
async fn gaps(c: &LiveClient) -> Result<Option<u32>> {
    let (_, snap) = c.fetch_machine(Mode::Tcp, KILN).await?;
    let data = snap.data.filter(|d| mw_factory_host::PlanSheet::matches(d));
    let sheet = data.map(|d| mw_factory_host::PlanSheet::decode(&d));
    let sheet = sheet.transpose().map_err(|e| anyhow!(e))?;
    Ok(sheet.map(|s| s.need.iter().map(|n| n.1).sum()))
}

#[tokio::test]
async fn a_client_has_a_kiln_built_from_its_plan() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |cfg| cfg.packs = packs())
        .await?
        .0;
    let c = &u.client;
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let pose = PlayerPose {
        feet: [0.5, 4.0, 0.5],
        ..here.pose
    };
    let step = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(pose),
    };
    c.update_presence(Mode::Tcp, step).await?;
    u.auth.tick()?;
    let missing = gaps(c).await?.context("控制器有清单")?;
    assert!(missing > 10, "{missing}");
    let give = |op: u64, what: &'static str| async move {
        let text = format!("/give {what}");
        c.submit_server_command(Mode::Tcp, OpId(op), &text).await
    };
    give(2, "work_depot").await?;
    let block = mw_crew::DEPOT_BLOCK.to_owned();
    let place = AuthorityCommand::PlaceBlock { pos: DEPOT, block };
    send(c, 3, place).await?;
    let build = AuthorityCommand::Crew {
        post: KILN,
        order: CrewOrder::Build,
    };
    send(c, 4, build).await?;
    for _ in 0..100 {
        u.auth.tick()?;
    }
    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 32).await?;
    let told = |part: &str| chat.messages.iter().any(|m| m.text.contains(part));
    assert!(told("已派飞行机搭建") && told("缺料暂停"));
    assert_eq!(gaps(c).await?, Some(missing), "没有料就一格不放");
    let put = |slot, count| AuthorityCommand::Container {
        pos: DEPOT,
        kind: 1,
        slot,
        count,
        expect_rev: 0,
    };
    for (op, what, n) in [(5, "kiln_brick 40", 40), (7, "kiln_port", 1)] {
        give(op, what).await?;
        send(c, op + 1, put(op as u16, n)).await?;
    }
    for _ in 0..200 {
        u.auth.tick()?;
    }
    assert_eq!(gaps(c).await?, None, "窑成形了");
    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 64).await?;
    assert!(chat.messages.iter().any(|m| m.text == "搭建完成"));
    u.handle.abort();
    Ok(())
}
