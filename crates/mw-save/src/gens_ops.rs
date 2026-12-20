//! 代文件布局的可写打开、开档后台区域校验巡检与目录级元数据读写辅助。

use crate::error::SaveError;
use crate::generation::{DirIo, GenStore, PatrolHandle, PatrolState};
use crate::gens::is_stub;
use crate::meta::WorldMeta;
use crate::store::DirStore;
use mw_world::BlockRegistry;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

impl DirStore {
    /// 可写打开已有存档（调用方须持有存档锁）。
    ///
    /// 代文件布局下会先清理崩溃遗留的孤儿受管文件；若当前代含区域文件，会先钉住开档时的
    /// `N` 与 `N-1` 两代并启动后台巡检线程校验第 `N` 代区域文件校验和。
    pub fn open_writable(
        dir: impl Into<PathBuf>,
        registry: &dyn BlockRegistry,
    ) -> Result<Self, SaveError> {
        Self::open_writable_gated(dir, registry, Arc::new(AtomicBool::new(true)))
    }

    /// 同 [`DirStore::open_writable`]，巡检线程等 `gate` 为 `true` 才开始（测试用）。
    #[doc(hidden)]
    pub fn open_writable_gated(
        dir: impl Into<PathBuf>,
        registry: &dyn BlockRegistry,
        gate: Arc<AtomicBool>,
    ) -> Result<Self, SaveError> {
        let dir = dir.into();
        let mut store = Self::open(&dir, registry)?;
        if let Some(g) = store.gens.as_mut() {
            if let Err(e) = g.store.cleanup_orphans() {
                store.problems.push(format!("清理孤儿文件失败：{e}"));
            }
            let refs = g.store.region_refs();
            if !refs.is_empty() {
                g.store.pin_open();
                g.patrol = Some(PatrolHandle::spawn_gated(dir, refs, gate));
            }
        }
        Ok(store)
    }

    /// 轮询开档后台区域校验巡检：
    /// - 校验通过时立即解除对开档 `N`、`N-1` 的钉住并清理过期受管文件；
    /// - 检出损坏时保持两代钉住不回收，并将诊断记入 [`DirStore::problems`]（仅一次）。
    pub fn poll_patrol(&mut self) {
        let result = self
            .gens
            .as_mut()
            .and_then(|g| g.patrol.as_mut().and_then(PatrolHandle::poll));
        match result {
            Some(PatrolState::Passed) if self.bg.is_some() => {
                // 旧视图不得做回收：后台写盘线程持有最新的代，由它解除钉住并回收。
                if let Some(g) = self.gens.as_mut() {
                    g.patrol = None;
                }
                if let Some(bg) = &self.bg {
                    bg.unpin.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            Some(PatrolState::Passed) => {
                if let Some(g) = self.gens.as_mut() {
                    g.patrol = None;
                    g.store.unpin();
                    let _ = g.store.cleanup_orphans();
                }
            }
            Some(PatrolState::Corrupt(errs)) => {
                self.problems.extend(errs);
            }
            Some(PatrolState::Running) | None => {}
        }
    }

    /// 当前被后台巡检钉住的旧代代号；未钉住或旧布局返回 `None`。
    pub fn pinned_generation(&self) -> Option<u64> {
        self.gens.as_ref().and_then(|g| g.store.pinned_generation())
    }
}

/// 读存档目录的世界元数据：旧布局读 `world.txt`，代文件布局读最新完整一代的元数据。
/// 全程只读，不创建目录或修改文件。
pub fn read_world_meta(dir: &Path) -> Result<WorldMeta, SaveError> {
    let text = std::fs::read_to_string(dir.join("world.txt"))?;
    if !is_stub(&text) {
        return WorldMeta::from_text(&text);
    }
    let store = GenStore::open(DirIo::open_readonly(dir)?)?;
    let bytes = store
        .read_meta()?
        .ok_or_else(|| SaveError::Corrupt("代文件存档没有元数据".into()))?;
    let text = String::from_utf8(bytes).map_err(|_| SaveError::Corrupt("元数据不是文本".into()))?;
    WorldMeta::from_text(&text)
}

/// 改写世界元数据：旧布局原子改 `world.txt`，代文件布局提交新的一代。
pub(crate) fn write_world_meta(dir: &Path, meta: &WorldMeta) -> Result<(), SaveError> {
    let text = std::fs::read_to_string(dir.join("world.txt"))?;
    if !is_stub(&text) {
        return crate::backup::write_atomic(&dir.join("world.txt"), meta.to_text().as_bytes());
    }
    let mut store = GenStore::open(DirIo::new(dir)?)?;
    let mut tx = store.begin_commit();
    tx.set_meta(meta.to_text().into_bytes());
    tx.commit(0).map(|_| ())
}

/// 代文件布局下，备份只需要的文件名：当前代清单、它引用的全部文件和桩。
/// 旧布局，或存档已经读不出（备份要尽力保住现场，此时整目录复制）返回 `None`。
pub(crate) fn current_files(dir: &Path) -> Option<BTreeSet<String>> {
    let text = std::fs::read_to_string(dir.join("world.txt")).ok()?;
    if !is_stub(&text) {
        return None;
    }
    committed_files(dir).ok()
}

/// 已知是代文件布局时，不能把缺失的清单当成可发布的旧布局。
pub(crate) fn committed_files(dir: &Path) -> Result<BTreeSet<String>, SaveError> {
    let store = GenStore::open(DirIo::open_readonly(dir)?)?;
    let m = store
        .manifest()
        .ok_or_else(|| SaveError::Corrupt("代文件存档缺少清单".into()))?;
    let mut names: BTreeSet<String> = BTreeSet::from(["world.txt".to_string()]);
    names.insert(format!("save.{}.manifest", m.gen));
    names.extend(m.files().map(String::from));
    Ok(names)
}
