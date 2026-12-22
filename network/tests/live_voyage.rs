//! 联机远行：舱不全时不动，搭好后右键起航扣燃料、到远外域，右键返航信标回本土。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, PlayerMove, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_voyage::capsule::{self, CONSOLE};
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

const TICKET: [u8; 32] = [67; 32];
const AT: [i32; 3] = [3, 1, 3];
/// 一个没搭舱的控制台。
const BARE: [i32; 3] = [0, 1, 4];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);

fn plan_ids() -> Vec<mw_runtime::PackManifest> {
    mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect()
}

/// 带远行方块的存档：出生点旁是一座远行舱，外加一个没搭舱的控制台。
fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    mw_worldgen::Palette::register(&mut blocks).map_err(anyhow::Error::msg)?;
    let plan = mw_runtime::PackPlan {
        ordered: plan_ids(),
    };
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
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: [i32; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put([x, 0, z], "base:stone");
        }
    }
    for (o, name) in capsule::layout() {
        put([AT[0] + o[0], AT[1] + o[1], AT[2] + o[2]], name);
    }
    put(AT, CONSOLE);
    put(BARE, CONSOLE);
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(mw_runtime::WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(())
}

fn grants() -> Result<AuthorityGrants> {
    use std::fmt::Write as _;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("access.txt");
    let mut digest = String::new();
    for b in hash_ticket(&TICKET) {
        write!(digest, "{b:02x}")?;
    }
    std::fs::write(
        &path,
        format!("revision 1\n{digest} 7 1 0 0 0\nregion 7 edit -1 0 -1 1 7 1\n"),
    )?;
    let mut g = AuthorityGrants::from_access_file(&path)?.1;
    g.track_position(PlayerId(7), [0.5, 1.0, 0.5]);
    g.grant_commands(PlayerId(7), [CommandPerm::Give]);
    Ok(g)
}

/// 取落点并入场，返回脚底位置。
async fn join(c: &LiveClient) -> Result<[f32; 3]> {
    let feet = c.fetch_spawn(Mode::Tcp).await?.feet;
    let (_, joined) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    // 位姿发布出去之后服务端才认得玩家站在哪。
    c.update_presence(
        Mode::Tcp,
        PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        },
    )
    .await?;
    Ok(feet)
}

async fn right_click(c: &LiveClient, op: u64, pos: [i32; 3]) -> bool {
    let cmd = AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await.is_ok()
}

/// 服务端用的物品表：与服务端同样的追加顺序。
fn items() -> Result<mw_items::ItemRegistry> {
    let plan = mw_runtime::PackPlan {
        ordered: plan_ids(),
    };
    let fill = || -> Result<mw_items::Catalog> {
        let mut c = mw_items::Catalog::default();
        mw_sandbox::append_items(&mut c)?;
        mw_packs::builtin().append_items(&plan, &mut c)?;
        Ok(c)
    };
    let known = fill()?.build()?.0;
    let mut all = fill()?;
    mw_packs::builtin().append_late_items(&plan, &mut all, &known)?;
    mw_voyage::blocks::append_items(&mut all)?;
    Ok(all.build()?.0)
}

async fn count(c: &LiveClient, item: &str) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = items()?;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).unwrap();
    Ok(inv.inv.count(id))
}

#[tokio::test]
async fn a_capsule_launches_on_the_server_and_the_beacon_brings_the_player_back() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut cfg = AuthorityConfig::new(&dir, grants()?);
    cfg.packs = plan_ids();
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(async move {
        let _ = server.run().await;
    });
    let start = join(&c).await?;
    c.submit_server_command(Mode::Tcp, OpId(1), "/give coke 100")
        .await?;

    assert!(!right_click(&c, 2, BARE).await, "光有控制台不起航");
    assert_eq!(count(&c, "coke").await?, 100);
    assert!(right_click(&c, 5, AT).await, "搭好就起航");

    let away = join(&c).await?;
    assert_eq!(count(&c, "coke").await?, 20, "往返 160 份，焦炭每个 2 份");
    // 信标立在落点右边两格，高度随地形。
    let beacon_y = away[1].floor() as i32;
    let mut back = false;
    for (op, dy) in (10..).zip([0, -1, 1, -2, 2, -3, 3]) {
        if right_click(&c, op, [2, beacon_y + dy, 0]).await {
            back = true;
            break;
        }
    }
    assert!(back, "右键信标返航，落点 {away:?}");
    let home_again = join(&c).await?;
    assert_eq!(home_again, start);
    task.abort();
    Ok(())
}
