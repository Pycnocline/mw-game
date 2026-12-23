//! 代文件布局世界的另存。

use crate::error::SaveError;
use crate::generation::{DirIo, GenStore, SaveIo};
use crate::gens::{Gens, STUB};
use crate::store::DirStore;

impl DirStore {
    /// 另存代文件布局世界的已落盘地形：把当前代的区域和状态域提交成新目录的第 1 代。
    pub(crate) fn fork_generational(&self, out: &mut Self) -> Result<(), SaveError> {
        if self.bg.is_some() {
            return Err(SaveError::Corrupt("后台写盘模式不支持另存".into()));
        }
        let src = self.gens.as_ref().expect("代文件布局");
        let mut store = GenStore::open(DirIo::new(&out.dir)?)?;
        let mut tx = store.begin_commit();
        tx.set_meta(out.meta.to_text().into_bytes());
        if let Some(m) = src.store.manifest() {
            for r in m.regions.keys() {
                if m.region_deltas.contains_key(r) {
                    if let Some(entries) = src.store.read_region_entries(*r)? {
                        tx.put_region(*r, crate::region::encode_v2(&entries));
                    }
                } else if let Some(b) = src.store.read_region(*r)? {
                    tx.put_region(*r, b);
                }
            }
            for d in m.domains.keys() {
                if let Some(b) = src.store.read_domain(d)? {
                    tx.put_domain(d, b);
                }
            }
            // 额外维度：声明（含空维度）、区域和状态域都要带走。
            for dim in &m.dims {
                tx.declare_dim(dim);
            }
            for (dim, r) in m.dim_regions.keys() {
                let key = (dim.clone(), *r);
                if m.dim_region_deltas.contains_key(&key) {
                    if let Some(entries) = src.store.read_region_entries_in(dim, *r)? {
                        tx.put_region_in(dim, *r, crate::region::encode_v2(&entries));
                    }
                } else if let Some(b) = src.store.read_region_in(dim, *r)? {
                    tx.put_region_in(dim, *r, b);
                }
            }
            for (dim, d) in m.dim_domains.keys() {
                if let Some(b) = src.store.read_domain_in(dim, d)? {
                    tx.put_domain_in(dim, d, b);
                }
            }
        }
        tx.commit(0)?;
        crate::backup::write_atomic(&out.dir.join("world.txt"), STUB.as_bytes())?;
        DirIo::new(&out.dir)?.fsync_dir()?;
        out.gens = Some(Gens {
            store,
            batch: None,
            patrol: None,
        });
        Ok(())
    }
}
