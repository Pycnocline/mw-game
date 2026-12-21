//! 版本更新的存档明确拒绝打开，目录里的文件一个字节也不动（#1781 场景 2）。

mod background_common;
use background_common::temp;
use mw_save::{DirStore, SaveError, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, BlockRegistry};
use std::collections::BTreeMap;
use std::path::Path;

struct NoBlocks;
impl BlockRegistry for NoBlocks {
    fn len(&self) -> usize {
        0
    }
    fn def(&self, _: BlockId) -> Option<&BlockDef> {
        None
    }
    fn lookup(&self, _: &str) -> Option<BlockId> {
        None
    }
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            let name = e.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(e.path()).unwrap())
        })
        .collect()
}

#[test]
fn newer_stub_or_manifest_is_rejected_without_touching_anything() {
    for (name, text) in [
        ("world.txt", "mw-world-save 9\nlayout manifest\n"),
        ("save.99.manifest", "mw-save-manifest 9\nfuture\n"),
    ] {
        let dir = temp(&format!("newer-{name}"));
        let mut store = DirStore::create(&dir, &NoBlocks, WorldMeta::default()).unwrap();
        store.write_state("sample", b"kept").unwrap();
        drop(store);
        std::fs::write(dir.join(name), text).unwrap();
        let before = files(&dir);
        let opened = DirStore::open(&dir, &NoBlocks);
        assert!(
            matches!(opened, Err(SaveError::Version(9))),
            "{name}：{:?}",
            opened.err()
        );
        assert_eq!(files(&dir), before, "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
