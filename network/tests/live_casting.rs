//! 联机的砂床浇铸：整张砂床交给服务端，铸成才扣铜锡、发铸件，砂床和手艺重开服务端还在。

use anyhow::{anyhow, Context, Result};
use mw_casting::{bed_text, read_window, Bed, LAYOUTS, SPOUT};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [55; 32];
const BED: [i32; 3] = [1, 1, 0];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);

/// 从浇口把每个铸模都连上的一套槽：按格子广度优先找最短路。
fn channels() -> Bed {
    use mw_casting::{H, W};
    let layout = &LAYOUTS[0];
    let mut bed = Bed::default();
    for mold in 0..layout.molds.len() {
        let mut from = std::collections::BTreeMap::from([(SPOUT, SPOUT)]);
        let mut queue = std::collections::VecDeque::from([SPOUT]);
        'search: while let Some(at) = queue.pop_front() {
            let (x, y) = (i32::from(at.0), i32::from(at.1));
            for (nx, ny) in [(x + 1, y), (x, y + 1), (x, y - 1), (x - 1, y)] {
                if !(0..i32::from(W)).contains(&nx) || !(0..i32::from(H)).contains(&ny) {
                    continue;
                }
                let next = (nx as u8, ny as u8);
                match layout.mold_at(next) {
                    Some(m) if m == mold => {
                        let mut back = at;
                        while back != SPOUT {
                            bed.dig(back, true);
                            back = from[&back];
                        }
                        break 'search;
                    }
                    Some(_) => {}
                    None => {
                        if let std::collections::btree_map::Entry::Vacant(e) = from.entry(next) {
                            e.insert(at);
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
    }
    bed
}

async fn open(dir: &Path, id: &Identity) -> Result<(Arc<AuthorityService>, LiveClient)> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HOME)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok((auth, c))
}

async fn intent(c: &LiveClient, op: u64, verb: &str, bed: &Bed) -> Result<()> {
    let cmd = AuthorityCommand::Intent {
        system: "casting".into(),
        verb: verb.into(),
        arg: bed_text(BED, bed),
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

async fn count(c: &LiveClient, item: &str) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    Ok(inv.inv.count(items.id(item).context("item")?))
}

async fn stored(c: &LiveClient) -> Result<mw_casting::Beds> {
    let (_, snap) = c.fetch_machine(Mode::Tcp, BED).await?;
    let data = snap.data.context("no casting window")?;
    read_window(&data)
        .context("not a casting window")?
        .map_err(|e| anyhow!(e))
}

#[tokio::test]
async fn a_pour_takes_metal_once_and_the_bed_survives_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow!(e))?;
    mw_sandbox::campfire::register_campfire_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    mw_sandbox::casting_bed::register_casting_blocks(&mut blocks).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 11,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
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
    put(BED, mw_sandbox::casting_bed::CASTING_BED);
    put([2, 1, 0], "base:campfire");
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (auth, c) = open(&dir, &id).await?;
    let bed = channels();
    assert!(bed.pour().done(), "{:?}", bed.pour());
    let copper = bed.layout().copper;
    c.submit_server_command(Mode::Tcp, OpId(1), &format!("/give copper_ingot {copper}"))
        .await?;
    // 只有铜、没有锡：不铸，铜一块不少。
    assert!(intent(&c, 2, "pour", &bed).await.is_err());
    assert_eq!(count(&c, "copper_ingot").await?, copper);
    c.submit_server_command(Mode::Tcp, OpId(3), &format!("/give tin_ore {}", bed.tin))
        .await?;
    intent(&c, 4, "pour", &bed).await.context("pour")?;
    assert_eq!(count(&c, "copper_ingot").await?, 0);
    assert_eq!(count(&c, "tin_ore").await?, 0);
    for item in bed.layout().molds.iter().filter_map(|m| m.item) {
        assert_eq!(count(&c, item).await?, 1, "{item}");
    }
    let beds = stored(&c).await?;
    assert_eq!(beds.get(BED), bed);
    assert!(beds.learned(0).is_some());

    auth.save_at_boundary(&dir)?;
    drop((auth, c));
    let (_auth, c) = open(&dir, &id).await?;
    // 重开后先随便发一条命令让玩家入场；真实客户端靠上报位置做到。
    c.submit_server_command(Mode::Tcp, OpId(20), "/give stone 1")
        .await?;
    assert_eq!(stored(&c).await?, beds);
    Ok(())
}
