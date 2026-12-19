use crate::{
    plan::{backup, kind, JOURNAL, META},
    MigrateError,
    MigrateError::{InvalidBackup, InvalidJournal},
    SaveFs,
};
use std::collections::BTreeSet;

pub fn write(
    fs: &mut dyn SaveFs,
    dir: &str,
    targets: &[String],
    marker: &str,
) -> Result<(), MigrateError> {
    let text = format!("{dir}\n{}\n{marker}\n", targets.join("\n"));
    fs.write_atomic(JOURNAL, text.as_bytes())?;
    if fs.read(JOURNAL)? != text.as_bytes() {
        return Err(InvalidJournal);
    }
    Ok(())
}

fn strip_corrupt_suffix(name: &str) -> &str {
    let Some(stem) = name.strip_suffix(".corrupt") else {
        return name;
    };
    if let Some((orig, tail)) = stem.rsplit_once('.') {
        let (stamp, seq_ok) = match tail.split_once('-') {
            Some((s, n)) => (s, !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
            None => (tail, true),
        };
        if !stamp.is_empty() && stamp.bytes().all(|b| b.is_ascii_digit()) && seq_ok {
            return orig;
        }
    }
    stem
}

pub fn recover(fs: &mut dyn SaveFs) -> Result<bool, MigrateError> {
    let files = fs.list()?;
    if !files.iter().any(|f| f == JOURNAL) {
        return Ok(false);
    }
    let bytes = fs.read(JOURNAL)?;
    let mut lines = std::str::from_utf8(&bytes)
        .map_err(|_| InvalidJournal)?
        .lines();
    let dir = lines.next().filter(|d| backup(d)).ok_or(InvalidJournal)?;
    let phase = lines.next_back().ok_or(InvalidJournal)?;
    let names: BTreeSet<_> = lines.collect();
    if names.is_empty()
        || names.iter().any(|n| {
            let original = strip_corrupt_suffix(n);
            kind(original).scope().is_none() || !names.contains(original)
        })
    {
        return Err(InvalidJournal);
    }
    match phase {
        // No original may have changed yet. Remove only the interrupted backup.
        "prepare" => {
            for f in files.iter().filter(|f| f.starts_with(&format!("{dir}/"))) {
                fs.remove(f)?;
            }
        }
        "begin" => {
            // Read every necessary original before changing a single target.
            let mut originals = Vec::new();
            let mut remove = Vec::new();
            for name in names {
                let copy = format!("{dir}/{name}");
                if files.binary_search(&copy).is_ok() {
                    originals.push((name, fs.read(&copy)?));
                } else if name.ends_with(".corrupt") {
                    remove.push(name);
                } else {
                    return Err(InvalidBackup);
                }
            }
            originals.sort_by_key(|(name, _)| *name == META);
            for (name, b) in originals {
                if files.iter().any(|f| f == name) && fs.read(name)? == b {
                    continue;
                }
                fs.write_atomic(name, &b)?;
                if fs.read(name)? != b {
                    return Err(InvalidBackup);
                }
            }
            for name in remove {
                if files.iter().any(|f| f == name) {
                    fs.remove(name)?;
                }
            }
        }
        _ => return Err(InvalidJournal),
    }
    fs.remove(JOURNAL)?;
    Ok(true)
}

fn backup_key(name: &str) -> Option<(u32, u64, u64)> {
    let (v, rest) = name
        .strip_prefix("backup.v")
        .and_then(|s| s.split_once('.'))?;
    let (stamp, seq) = match rest.split_once('-') {
        Some((s, n)) => (s.parse().ok()?, n.parse().ok()?),
        None => (rest.parse().ok()?, 0),
    };
    Some((v.parse().ok()?, stamp, seq))
}

pub fn prune(fs: &mut dyn SaveFs, keep: usize, current: &str) -> Result<(), MigrateError> {
    let names = fs.list()?;
    let mut dirs = BTreeSet::new();
    for f in &names {
        if let Some((dir, _)) = f.split_once('/') {
            if backup(dir) && dir != current {
                if let Some(key) = backup_key(dir) {
                    dirs.insert((key, dir));
                }
            }
        }
    }
    let to_delete = dirs.len().saturating_sub(keep.saturating_sub(1));
    for dir in dirs
        .into_iter()
        .map(|(_, dir)| dir)
        .take(to_delete)
        .chain((keep == 0).then_some(current))
    {
        let prefix = format!("{dir}/");
        for name in names.iter().filter(|n| n.starts_with(&prefix)) {
            fs.remove(name)?;
        }
    }
    Ok(())
}
