use super::{CatalogError, CatalogFile, Entry, Phase};
use std::collections::{BTreeMap, BTreeSet};
use CatalogError::*;

pub(super) fn valid(id: &str) -> bool {
    if let Some(key) = id.strip_prefix("material:") {
        return !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase());
    }
    let Some(key) = id.strip_prefix("base:") else {
        return false;
    };
    key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.split('_').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn check_entry(e: &Entry, exists: &dyn Fn(&str) -> bool, errors: &mut Vec<CatalogError>) {
    if e.ids.is_empty() {
        errors.push(BadId {
            id: e.listed_as.clone(),
        });
    }
    let id = e.ids.first().unwrap_or(&e.listed_as);
    if e.phase == Phase::Skip {
        if e.skip_reason.as_ref().is_none_or(|s| s.trim().is_empty()) {
            errors.push(SkipWithoutReason { id: id.clone() });
        }
    } else if e.skip_reason.is_some() {
        errors.push(ReasonWithoutSkip { id: id.clone() });
    }
    let mut reported = BTreeSet::new();
    for id in &e.existing {
        if !e.ids.contains(id) || !reported.insert(id) {
            errors.push(ExistingMismatch {
                id: id.clone(),
                expected: false,
            });
        }
    }
    for id in &e.ids {
        if !valid(id) {
            errors.push(BadId { id: id.clone() });
        }
        let expected = exists(id);
        if expected != reported.contains(id) {
            errors.push(ExistingMismatch {
                id: id.clone(),
                expected,
            });
        }
    }
    for key in e.attrs.keys().filter_map(|k| k.strip_prefix("owner:")) {
        if !e.ids.iter().any(|i| i == key) {
            errors.push(BadId { id: key.to_owned() });
        }
    }
}

/// 同时检查所有类的条目，收集全部错误。未装入的类可稍后加入再核对。
pub fn check(files: &[CatalogFile], exists: &dyn Fn(&str) -> bool) -> Vec<CatalogError> {
    let mut errors = Vec::new();
    let catalogs: BTreeSet<_> = files.iter().map(|f| f.catalog.as_str()).collect();
    let mut ids = BTreeSet::new();
    let mut declarations: BTreeMap<&str, (&str, String)> = BTreeMap::new();
    for file in files {
        for e in &file.entries {
            check_entry(e, exists, &mut errors);
            let source = format!("{}/{}§{} {}", file.catalog, e.file, e.section, e.listed_as);
            let mut local = BTreeSet::new();
            for id in &e.ids {
                ids.insert(id);
                if e.owner_for(id).is_some() {
                    if !local.insert(id) {
                        errors.push(Duplicate {
                            id: id.clone(),
                            first: source.clone(),
                            second: source.clone(),
                        });
                    }
                    continue;
                }
                if let Some((_, first)) = declarations.get(id.as_str()) {
                    errors.push(Duplicate {
                        id: id.clone(),
                        first: first.clone(),
                        second: source.clone(),
                    });
                } else {
                    declarations.insert(id, (&file.catalog, source.clone()));
                }
            }
        }
    }
    for file in files {
        for e in &file.entries {
            for id in &e.ids {
                if let Some(target) = &e.alias_of {
                    if target == id || (!ids.contains(target) && !exists(target)) {
                        errors.push(DanglingRef {
                            id: id.clone(),
                            target: target.clone(),
                        });
                    }
                }
                if let Some(owner) = e.owner_for(id) {
                    if owner.is_empty()
                        || owner == file.catalog
                        || catalogs.contains(owner)
                            && declarations.get(id.as_str()).map(|(name, _)| *name) != Some(owner)
                    {
                        errors.push(DanglingRef {
                            id: id.clone(),
                            target: owner.to_owned(),
                        });
                    }
                }
            }
        }
    }
    errors
}
