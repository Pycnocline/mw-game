//! 另存已落盘地形（旧布局与代文件布局）。

use crate::backup::write_atomic;
use crate::error::SaveError;
use crate::region;
use crate::store::DirStore;
use mw_world::BlockRegistry;
use std::fs;
use std::path::PathBuf;

impl DirStore {
    /// 另存已落盘地形，沿用名称表、未访问区块及已停用的状态域。启用域由宿主随后写回。
    pub fn fork_terrain(
        &self,
        dir: impl Into<PathBuf>,
        registry: &dyn BlockRegistry,
    ) -> Result<Self, SaveError> {
        if !self.dirty.is_empty() || self.dim_dirty() {
            return Err(SaveError::Corrupt("另存前需要先写回修改过的区块".into()));
        }
        let mut out = Self::new(dir.into(), registry, self.meta.clone());
        let created = !out.dir.try_exists()?;
        if !created && out.dir.join("world.txt").try_exists()? {
            return Err(SaveError::Corrupt("目录里已有存档".into()));
        }
        if created {
            fs::create_dir_all(&out.dir)?;
        }
        let copied = if self.gens.is_some() {
            self.fork_generational(&mut out)
        } else {
            self.copy_terrain(&out)
        };
        if let Err(e) = copied {
            if created {
                let _ = fs::remove_dir_all(&out.dir);
            }
            return Err(e);
        }
        Ok(out)
    }

    fn copy_terrain(&self, out: &Self) -> Result<(), SaveError> {
        for file in fs::read_dir(&self.dir)? {
            let file = file?;
            let name = file.file_name();
            let Some(n) = name.to_str().filter(|s| {
                (s.starts_with("r.") && s.ends_with(".mwr"))
                    || (s.starts_with("state.") && s.ends_with(".mws"))
            }) else {
                continue;
            };
            let dst = out.dir.join(n);
            if !file.file_type()?.is_file() || dst.try_exists()? {
                return Err(SaveError::Corrupt(format!("区域文件无法另存 {n}")));
            }
            let bytes = fs::read(file.path())?;
            if n.starts_with("state.") {
                crate::state::decode(&bytes)?;
            } else {
                let entries = region::decode(&bytes)?;
                for pos in entries.keys() {
                    if region::file_name(region::region_of(*pos)) != n {
                        return Err(SaveError::Corrupt(format!("区块与区域文件不符 {n}")));
                    }
                }
            }
            write_atomic(&dst, &bytes)?;
        }
        write_atomic(&out.dir.join("world.txt"), out.meta.to_text().as_bytes())?;
        Ok(())
    }
}
