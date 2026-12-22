//! 联机远行测试共用的存档、授权和客户端操作。

use anyhow::Result;
use mw_mod_containers::{Chest, Containers, CHEST_SLOTS};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, PlayerMove, LOOK_NONE,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_voyage::capsule::{self, CONSOLE};
use mw_voyage::station::Station;
use mw_voyage::structures::{drill_layout, port_layout, CARGO_CONSOLE};
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

pub const TICKET: [u8; 32] = [67; 32];
pub const AT: [i32; 3] = [3, 1, 3];
/// 一个没搭舱的控制台。
pub const BARE: [i32; 3] = [0, 1, 4];
pub const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
/// 起航控制台旁装燃料和收货的箱子。
pub const CHEST: [i32; 3] = [4, 1, 3];
/// 外域的货运控制台。
pub const PORT: [i32; 3] = [4, 2, 4];

pub fn put(chunk: &mut Chunk, blocks: &Registry, at: [i32; 3], name: &str) {
    let [x, y, z] = at.map(|c| c as u8);
    chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
}

pub fn floored(blocks: &Registry) -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            put(&mut chunk, blocks, [x, 0, z], "base:stone");
        }
    }
    chunk
}

pub fn add(at: [i32; 3], o: [i32; 3]) -> [i32; 3] {
    [at[0] + o[0], at[1] + o[1], at[2] + o[2]]
}

/// 外域出生处换成平地，上面摆好发射台和两座钻机。
pub fn far_column(blocks: &Registry) -> Vec<(ChunkPos, Chunk)> {
    let mut floor = floored(blocks);
    for (o, name) in port_layout() {
        put(&mut floor, blocks, add(PORT, o), name);
    }
    put(&mut floor, blocks, PORT, CARGO_CONSOLE);
    for ore in [[10, 1, 10], [10, 1, 4]] {
        put(&mut floor, blocks, ore, "base:outcrop_tungsten");
        for (o, name) in drill_layout() {
            put(&mut floor, blocks, add(ore, o), name);
        }
    }
    // 落脚点从 y=1 往上找，出生处和信标处垫一层。
    for at in [[0, 1, 0], [2, 1, 0]] {
        put(&mut floor, blocks, at, "base:stone");
    }
    let mut column = vec![(HOME, floor)];
    column.extend((1..8).map(|y| (ChunkPos::new(0, y, 0), Chunk::default())));
    column
}

/// 存档里先记着一座开了张的发射台：一舱 300 份刚要到，2 秒后发下一舱。
/// `site` 是起航控制台，`clock` 是开服时的货运时钟。
pub fn voyage_record(site: [i32; 3], clock: u64) -> Vec<u8> {
    let home = Station {
        site: Some(site),
        ..Station::default()
    };
    let mut far = Station {
        port: Some(PORT),
        ..Station::default()
    };
    far.freight.set_drills(0, 1);
    far.freight.advance(600_000, 2, |_| true);
    let mut out = Vec::new();
    out.extend(1u64.to_le_bytes());
    out.extend(clock.to_le_bytes());
    out.push(2);
    for (dim, station) in [("base:overworld", home), ("base:far", far)] {
        out.push(dim.len() as u8);
        out.extend(dim.as_bytes());
        let bytes = station.encode();
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    out
}

pub fn fuel_chest(at: [i32; 3]) -> Result<Containers> {
    let reg = Arc::new(items()?);
    let mut cells = vec![None; CHEST_SLOTS];
    let coke = reg.id("coke").expect("coke");
    for cell in cells.iter_mut().take(2) {
        *cell = Some(mw_items::ItemStack::new(coke, 64));
    }
    let mut all = Containers::new(reg.clone());
    all.insert(at, Chest::from_slots(cells, reg));
    Ok(all)
}

pub fn plan_ids() -> Vec<mw_runtime::PackManifest> {
    mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect()
}

/// 带远行方块的存档：出生点旁是一座远行舱，外加一个没搭舱的控制台。
pub fn make_save(dir: &Path, freight: bool) -> Result<()> {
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
    let mut chunk = floored(&blocks);
    for (o, name) in capsule::layout() {
        put(&mut chunk, &blocks, add(AT, o), name);
    }
    put(&mut chunk, &blocks, AT, CONSOLE);
    put(&mut chunk, &blocks, BARE, CONSOLE);
    if freight {
        put(&mut chunk, &blocks, CHEST, "base:chest");
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = mw_runtime::ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(mw_runtime::WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    if freight {
        store.write_state(
            "chests",
            &fuel_chest(CHEST)?.encode().map_err(anyhow::Error::msg)?,
        )?;
        store.write_state("authority-voyage", &voyage_record(AT, 1_198_000))?;
        let far = mw_worldgen::dimension::DimensionId::parse(mw_voyage::FAR_DIMENSION)
            .map_err(anyhow::Error::msg)?;
        store.in_dimension(&far.file_slug(), |s| {
            for (pos, chunk) in far_column(&blocks) {
                s.put(pos, &chunk);
            }
        });
    }
    store.flush()?;
    Ok(())
}

pub fn grants() -> Result<AuthorityGrants> {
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
pub async fn join(c: &LiveClient) -> Result<[f32; 3]> {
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

pub async fn right_click(c: &LiveClient, op: u64, pos: [i32; 3]) -> bool {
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
pub fn items() -> Result<mw_items::ItemRegistry> {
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

pub async fn count(c: &LiveClient, item: &str) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = items()?;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).unwrap();
    Ok(inv.inv.count(id))
}

pub struct Rig {
    pub home: tempfile::TempDir,
    pub auth: Arc<AuthorityService>,
    pub c: LiveClient,
}

pub async fn rig(freight: bool) -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, freight)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut cfg = AuthorityConfig::new(&dir, grants()?);
    cfg.packs = plan_ids();
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    auth.spawn_ticker(std::time::Duration::from_millis(50));
    Ok(Rig { home, auth, c })
}
