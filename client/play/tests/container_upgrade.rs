//! 从手写的旧版载荷开局，核对双域事务、错误保全和独立于当前编号的迁移。
#[allow(dead_code)]
mod common;
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_save::{DirStore, StateStore, WorldMeta};
use mw_world::{BlockPos, Registry};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const A: BlockPos = BlockPos { x: -9, y: 8, z: 7 };
const B: BlockPos = BlockPos { x: 4, y: 5, z: 6 };
struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Dir {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "mw-container-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        // 强制从旧布局开始，独立覆盖首次迁移和已导入代文件的两条路径。
        let mut meta = WorldMeta {
            seed: 7,
            spawn: Some([0, 64, 0]),
            ..Default::default()
        };
        meta.records.insert("overrides".into(), String::new());
        meta.records
            .insert("profile".into(), WorldProfile::stable().encode());
        let mut registry = Registry::new();
        mw_sandbox::blocks::register_basic_blocks(&mut registry).unwrap();
        DirStore::create_legacy(&root, &registry, meta).unwrap();
        Self(root)
    }
    fn open(&self) -> Result<VoxelGame, String> {
        VoxelGame::open_with_packs(
            &Default::default(),
            Some(self.0.clone()),
            7,
            common::cfg(),
            WorldProfile::stable(),
            PackConfig::sandbox_only(),
        )
    }
    fn store(&self) -> DirStore {
        DirStore::open(&self.0, &Registry::new()).unwrap()
    }
    fn fail(&self) -> String {
        let snapshot = || {
            ["world.txt", "state.chests.mws", "state.furnaces.mws"]
                .map(|name| std::fs::read(self.0.join(name)).ok())
        };
        let before = snapshot();
        let generation = self.store().generation();
        let Err(e) = self.open() else {
            panic!("错误档不应打开")
        };
        assert_eq!(snapshot(), before, "拒开后必须保留原布局及原始载荷");
        assert_eq!(self.store().generation(), generation);
        if generation.is_none() {
            assert!(!self.0.join("save.1.manifest").exists());
        }
        e
    }
}

fn header(v: u8, pos: BlockPos) -> Vec<u8> {
    let mut b = vec![v, 1, 0, 0, 0];
    for x in [pos.x, pos.y, pos.z] {
        b.extend(x.to_le_bytes());
    }
    b
}

fn old_chest(v: u8, id: u32, count: u32) -> Vec<u8> {
    let mut b = header(v, A);
    if v == 2 {
        b.extend(27u32.to_le_bytes());
    }
    b.extend(id.to_le_bytes());
    b.extend(count.to_le_bytes());
    b.extend(12u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend([0; 25 * 8]);
    b
}

fn old_furnace() -> Vec<u8> {
    let mut b = header(1, B);
    for t in [3u64, 4, 5, 6] {
        b.extend(t.to_le_bytes());
    }
    b.extend(b"\x03\x00abc\x04\x00sand");
    b.extend(9u32.to_le_bytes());
    b.extend([0; 6]);
    b
}

#[test]
fn both_layouts_upgrade_together_and_preserve_old_counts_and_clocks() {
    for v in [1, 2] {
        for generations in [false, true] {
            let d = Dir::new();
            let mut store = d.store();
            store
                .update_meta(|m| {
                    m.records.remove("profile");
                })
                .unwrap();
            store.write_state("chests", &old_chest(v, 11, 123)).unwrap();
            store.write_state("furnaces", &old_furnace()).unwrap();
            store.write_state("witness", &[41, 42]).unwrap();
            drop(store);
            if generations {
                mw_migrate::upgrade_layout(&d.0, 1, 3).unwrap();
            }
            let old = d.store().generation();
            assert_eq!(old, generations.then_some(1));
            {
                let mut game = d.open().unwrap();
                let store = d.store();
                assert_eq!(store.generation(), Some(old.unwrap_or(0) + 1));
                assert!(!d.0.join("state.chests.mws").exists());
                assert!(!d.0.join("state.furnaces.mws").exists());
                let chests = mw_save::paged_entries::read_records(
                    &mut d.store(),
                    "chests",
                    &mut Default::default(),
                );
                assert_eq!(chests.unwrap().unwrap()[0], 4);
                assert_eq!(store.read_state_checked("furnaces").unwrap().unwrap()[0], 2);
                assert_eq!(
                    store.read_state_checked("witness").unwrap().unwrap(),
                    [41, 42]
                );
                if generations {
                    assert_eq!(mw_save::backup::list_backups(&d.0).unwrap().len(), 2);
                } else {
                    assert!(std::fs::read_dir(&d.0)
                        .unwrap()
                        .flatten()
                        .any(|e| e.file_name().to_string_lossy().starts_with("backup.v")));
                }
                game.save().unwrap();
            }
            let mut game = d.open().unwrap();
            let c = game.chest_at(A).unwrap();
            let stack = c.read().unwrap().slots()[0].unwrap();
            assert_eq!(
                stack,
                mw_items::ItemStack::new(game.items().id("gear").unwrap(), 123)
            );
            let f = game.furnace_at(B).unwrap();
            let f = f.read().unwrap();
            assert_eq!(
                (f.fuel_left_ms, f.fuel_max_ms, f.progress_ms, f.duration_ms),
                (3, 4, 5, 6)
            );
            assert_eq!(f.active_recipe.as_deref(), Some("abc"));
            assert_eq!(
                f.inputs[0],
                Some(mw_items::ItemStack::new(
                    game.items().id("sand").unwrap(),
                    9
                ))
            );
        }
    }
}

#[test]
fn missing_profile_only_blocks_nonempty_slots_outside_prefix() {
    for v in [1, 2] {
        let d = Dir::new();
        let mut store = d.store();
        store
            .update_meta(|m| {
                m.records.remove("profile");
            })
            .unwrap();
        let raw = old_chest(v, 12, 1);
        store.write_state("chests", &raw).unwrap();
        store.write_state("furnaces", &old_furnace()).unwrap();
        let e = d.fail();
        assert!(
            e.contains("profile") && e.contains("12") && e.contains("-9") && e.contains("槽 0"),
            "{e}"
        );
        assert_eq!(store.read_state_checked("chests").unwrap().unwrap(), raw);
        assert_eq!(
            store.read_state_checked("furnaces").unwrap().unwrap(),
            old_furnace()
        );
        store.write_state("chests", &old_chest(v, 12, 0)).unwrap();
        assert!(d.open().is_ok());
    }
}

#[test]
fn corrupt_future_or_truncated_furnace_does_not_touch_either_file() {
    let d = Dir::new();
    let mut store = d.store();
    let chest = old_chest(2, 12, 1);
    store.write_state("chests", &chest).unwrap();
    let path = d.0.join("state.furnaces.mws");
    for bad in [vec![3, 0, 0, 0, 0], vec![2, 1], vec![2, 0, 0, 0, 0, 4]] {
        store.write_state("furnaces", &bad).unwrap();
        assert!(d.fail().contains("furnaces"));
        assert_eq!(store.read_state_checked("chests").unwrap().unwrap(), chest);
        assert_eq!(store.read_state_checked("furnaces").unwrap().unwrap(), bad);
    }
    std::fs::write(&path, b"broken").unwrap();
    assert!(d.fail().contains("furnaces"));
    assert_eq!(std::fs::read(&path).unwrap(), b"broken");
    std::fs::rename(&path, path.with_extension("corrupt")).unwrap();
    assert!(d.fail().contains("备份"));
    assert_eq!(store.read_state_checked("chests").unwrap().unwrap(), chest);
}

#[cfg(feature = "factory")]
#[test]
fn legacy_sandbox_id_12_is_glass_even_when_reopened_with_factory() {
    let d = Dir::new();
    let mut store = d.store();
    store.write_state("chests", &old_chest(2, 12, 8)).unwrap();
    let mut game = VoxelGame::open(Some(d.0.clone()), 7, common::cfg()).unwrap();
    assert_eq!(game.items().id("wire").unwrap().0, 12);
    let glass = game.items().id("glass").unwrap();
    let chest = game.chest_at(A).unwrap();
    assert_eq!(chest.read().unwrap().slots()[0].unwrap().item, glass);
    drop(game);
    let mut game = d.open().unwrap();
    // 重开后仍是玻璃；编号沿用存档记下的顺序，不随本次开了哪些包变。
    let glass = game.items().id("glass").unwrap();
    let chest = game.chest_at(A).unwrap();
    assert_eq!(chest.read().unwrap().slots()[0].unwrap().item, glass);
}

#[test]
fn a_skipped_or_quarantined_domain_is_not_empty_after_layout_import() {
    for file in ["state.chests.mws", "state.chests.mws.corrupt"] {
        let d = Dir::new();
        std::fs::write(d.0.join(file), b"corrupt").unwrap();
        mw_migrate::upgrade_layout(&d.0, 1, 3).unwrap();
        let before = d.store().generation();
        let err = d.fail();
        assert!(err.contains("chests") && err.contains("备份"), "{err}");
        assert_eq!(d.store().generation(), before);
        assert_eq!(std::fs::read(d.0.join(file)).unwrap(), b"corrupt");
    }
}

#[test]
fn bad_unrelated_domain_aborts_a_pending_two_domain_migration() {
    let d = Dir::new();
    let mut store = d.store();
    let old = old_chest(1, 11, 5);
    store.write_state("chests", &old).unwrap();
    store.write_state("furnaces", &old_furnace()).unwrap();
    let other = d.0.join("state.witness.mws");
    std::fs::write(&other, b"bad checksum").unwrap();
    d.fail();
    assert_eq!(store.read_state_checked("chests").unwrap().unwrap(), old);
    assert_eq!(
        store.read_state_checked("furnaces").unwrap().unwrap(),
        old_furnace()
    );
    assert_eq!(std::fs::read(&other).unwrap(), b"bad checksum");
}
