//! 生成用于黑盒验收的最小自包含演示目录（`save/`、`id/`、`ticket`、`access`、`names`）。

use anyhow::{ensure, Result};
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::{authority::hash_ticket, identity::Identity};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

const DEMO_TICKET: [u8; 32] = [73; 32];
const DEMO_POS: ChunkPos = ChunkPos::new(0, 0, 0);

pub(super) fn init_demo(dir: &Path) -> Result<()> {
    let save_dir = dir.join("save");
    ensure!(
        !save_dir.try_exists()?,
        "demo save directory already exists"
    );
    fs::create_dir_all(dir)?;

    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        records: [(
            "items.names".into(),
            "base:copper,base:iron,base:wood".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(&save_dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    store.put(DEMO_POS, &chunk);
    store.flush()?;

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 2000 3000 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();

    let id = Identity::load_or_create(&dir.join("id"))?;
    fs::write(dir.join("names"), "base:air\nbase:stone\nbase:sand\n")?;
    fs::write(dir.join("ticket"), DEMO_TICKET)?;
    let mut token = String::with_capacity(64);
    for b in hash_ticket(&DEMO_TICKET) {
        write!(&mut token, "{b:02x}")?;
    }
    fs::write(
        dir.join("access"),
        format!("revision 1\n{token} 7 3 0 0 0\nallow 7 give\n"),
    )?;
    println!("DEMO SPKI-SHA256 {}", id.fingerprint());
    Ok(())
}
