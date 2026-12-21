//! 度量用（忽略）：用展示世界的存档按区域模式开服，数登记常驻的耗时与内存。
//! `MW_SHOWCASE_DIR=<存档目录> cargo test --release --test open_showcase -- --ignored --nocapture`

use anyhow::Result;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_session::PlayerId;
use std::path::Path;
use std::time::Instant;

fn rss_mib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .unwrap_or(0)
        / 1024
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        std::fs::copy(e.path(), to.join(e.file_name()))?;
    }
    Ok(())
}

/// 客户端存档里的出生点区块是现生成的，没存；服务端开服要读它，所以在副本里补一个空的。
fn add_spawn_chunk(save: &Path) -> Result<()> {
    use mw_save::{ChunkStore, DirStore};
    use mw_world::{Chunk, ChunkPos, Registry, AIR};
    let mut reg = Registry::new();
    let packs = mw_packs::builtin();
    let plan = mw_runtime::PackPlan {
        ordered: packs.manifests(),
    };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs
            .register_blocks_at(&plan, stage, &mut reg)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    let mut store = DirStore::open(save, &reg)?;
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &Chunk::filled(AIR));
    store.flush()?;
    Ok(())
}

#[test]
#[ignore = "度量用：需要 MW_SHOWCASE_DIR"]
fn open_the_showcase_world_in_regional_mode() -> Result<()> {
    let Ok(dir) = std::env::var("MW_SHOWCASE_DIR") else {
        return Ok(());
    };
    let work = tempfile::tempdir()?;
    let save = work.path().join("save");
    copy(Path::new(&dir), &save)?;
    add_spawn_chunk(&save)?;
    let access = work.path().join("access.txt");
    let digest = hash_ticket(&[7u8; 32])
        .iter()
        .fold(String::new(), |mut acc, b| {
            use std::fmt::Write;
            let _ = write!(acc, "{b:02x}");
            acc
        });
    std::fs::write(
        &access,
        format!("revision 1\n{digest} 7 1 0 0 0\nregion 7 edit 44 4 3 44 4 3\n"),
    )?;
    let grants = AuthorityGrants::from_access_file(&access)?.1;
    let _ = PlayerId(7);
    let cfg = AuthorityConfig::from_saved(&save, grants);
    let before = rss_mib();
    let t = Instant::now();
    let auth = AuthorityService::open(cfg)?;
    println!("open {:?} rss {before} -> {} MiB", t.elapsed(), rss_mib());
    for _ in 0..40 {
        auth.tick()?;
    }
    println!("40 ticks done, rss {} MiB", rss_mib());
    Ok(())
}
