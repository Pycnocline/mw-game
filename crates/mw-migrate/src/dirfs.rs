use crate::{SaveError, SaveFs};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};
pub struct DirFs {
    root: PathBuf,
}
fn bad() -> SaveError {
    SaveError::Corrupt("invalid relative path or symbolic link".into())
}
impl DirFs {
    /// The host must exclude concurrent writers and path changes.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    fn path(&self, name: &str) -> Result<PathBuf, SaveError> {
        let mut path = self.root.clone();
        for part in name.split('/') {
            if part.is_empty()
                || part == "."
                || part == ".."
                || part.contains(['\\', ':', '\n', '\r'])
            {
                return Err(bad());
            }
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_symlink() => return Err(bad()),
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        Ok(path)
    }
}
fn collect(root: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), SaveError> {
    for item in fs::read_dir(root)? {
        let item = item?;
        let name = item.file_name().into_string().map_err(|_| bad())?;
        let full = format!("{prefix}{name}");
        if item.file_type()?.is_dir() {
            collect(&item.path(), &format!("{full}/"), out)?
        } else if item.file_type()?.is_file() {
            out.push(full)
        } else {
            return Err(bad());
        }
    }
    Ok(())
}
#[cfg(unix)]
fn sync(path: &Path) -> Result<(), SaveError> {
    fs::File::open(path.parent().ok_or_else(bad)?)?.sync_all()?;
    Ok(())
}
#[cfg(not(unix))]
fn sync(_: &Path) -> Result<(), SaveError> {
    Ok(())
}

impl SaveFs for DirFs {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        let mut out = vec![];
        collect(&self.root, "", &mut out)?;
        out.sort();
        Ok(out)
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        Ok(fs::read(self.path(name)?)?)
    }
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        match fs::metadata(self.path(name)?) {
            Ok(m) => Ok(Some(m.len())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn write_atomic(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        let dest = self.path(name)?;
        fs::create_dir_all(dest.parent().ok_or_else(bad)?)?;
        let mut serial = 0;
        let (temp, mut file) = loop {
            let temp = self.path(&format!("{name}.migrating.{serial}"))?;
            match fs::File::create_new(&temp) {
                Ok(f) => break (temp, f),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => serial += 1u64,
                Err(e) => return Err(e.into()),
            }
        };
        let result = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, &dest)?;
            sync(&dest)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        let dest = self.path(to)?;
        if dest.try_exists()? {
            return Err(std::io::Error::from(ErrorKind::AlreadyExists).into());
        }
        fs::rename(self.path(from)?, &dest)?;
        sync(&dest)
    }
    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        let p = self.path(name)?;
        match fs::remove_file(&p) {
            Ok(()) => {
                sync(&p)?;
                if name
                    .split_once('/')
                    .is_some_and(|(first, _)| crate::plan::backup(first))
                {
                    let mut folder = p.parent();
                    while let Some(dir) = folder.filter(|d| *d != self.root) {
                        match fs::remove_dir(dir) {
                            Ok(()) => sync(dir)?,
                            Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => break,
                            Err(e) => return Err(e.into()),
                        }
                        folder = dir.parent();
                    }
                }
                Ok(())
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{builtin, current_targets, migrate, Options, Outcome};
    use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta, Writer};
    use mw_world::{BlockDef, Chunk, ChunkPos, Registry};
    #[test]
    fn actual_store_round_trip() {
        let root = std::env::temp_dir().join(format!("mw-migrate-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        reg.register(BlockDef::solid("base:sand", 2)).unwrap();
        let pos = ChunkPos::new(-1, 0, 7);
        let mut store = DirStore::create_legacy(
            &root,
            &reg,
            WorldMeta {
                seed: 42,
                ..WorldMeta::default()
            },
        )
        .unwrap();
        let meta = store.meta().clone();
        store.put(pos, &Chunk::filled(stone));
        store.flush().unwrap();
        let mut w = Writer::new();
        w.u8(1).u32(5);
        let data = w.finish();
        store.write_state("machines", &data).unwrap();
        drop(store);
        let mut dir = DirFs::new(&root);
        assert!(dir.write_atomic("../escape", b"").is_err());
        assert_eq!(
            migrate(
                &mut dir,
                &builtin(),
                &current_targets(),
                &Options::default()
            )
            .outcome,
            Outcome::NoOp
        );
        let mut reopened = DirStore::open(&root, &reg).unwrap();
        assert_eq!(reopened.meta(), &meta);
        assert_eq!(reopened.get(pos).unwrap().unwrap().uniform(), Some(stone));
        assert_eq!(reopened.read_state("machines").unwrap(), Some(data));
        drop(reopened);
        let mut registry = builtin();
        registry
            .add(Box::new(crate::RenameBlocks {
                from: 1,
                renames: vec![("base:stone".into(), "base:rock".into())],
            }))
            .unwrap();
        let mut targets = current_targets();
        targets.meta = 2;
        let r = migrate(&mut dir, &registry, &targets, &Options::default());
        assert_eq!(r.outcome, Outcome::Migrated);
        assert!(String::from_utf8(dir.read("world.txt").unwrap())
            .unwrap()
            .contains("base:rock"));
        assert!(dir.read("backup.v1.0000/world.txt").is_ok());
        fs::remove_dir_all(root).unwrap();
    }
}
