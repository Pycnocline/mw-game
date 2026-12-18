//! Every expanded id has exactly one registering catalog entry across all
//! eight catalogs. Other catalogs may list it only as a reference, naming the
//! registering catalog in `owner`, and the named owner must be the one that
//! registers it. The thirteen ids that were once listed by two categories are
//! pinned by name.
#[allow(dead_code)]
mod catalog_support;
use catalog_support::files;
use std::collections::BTreeMap;

const CATALOGS: [&str; 8] = [
    "industry",
    "power",
    "logistics",
    "world",
    "bio",
    "magic",
    "endgame",
    "tools",
];

const FORMERLY_SHARED: [(&str, &str); 13] = [
    ("base:chest", "logistics"),
    ("base:cloth", "bio"),
    ("base:fiber", "bio"),
    ("base:freq_chest", "logistics"),
    ("base:gate_controller", "world"),
    ("base:hide", "bio"),
    ("base:loom", "bio"),
    ("base:rope", "bio"),
    ("base:specialty_frost_moss", "world"),
    ("base:specialty_resin_vine", "world"),
    ("base:spinner", "bio"),
    ("base:warehouse", "logistics"),
    ("base:yarn", "bio"),
];

#[test]
fn every_expanded_id_has_exactly_one_registrant() {
    let mut registrants: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut references: Vec<(String, String, String)> = Vec::new();
    for name in CATALOGS {
        for file in files(name) {
            for e in &file.entries {
                for id in &e.ids {
                    match e.owner_for(id) {
                        None => registrants
                            .entry(id.clone())
                            .or_default()
                            .push(file.catalog.clone()),
                        Some(owner) => {
                            references.push((id.clone(), file.catalog.clone(), owner.to_owned()))
                        }
                    }
                }
            }
        }
    }
    let many: Vec<_> = registrants.iter().filter(|(_, v)| v.len() > 1).collect();
    assert!(
        many.is_empty(),
        "registered by more than one entry: {many:?}"
    );
    for (id, from, owner) in references {
        let registered = registrants.get(&id).map(|v| v[0].as_str());
        assert_eq!(
            registered,
            Some(owner.as_str()),
            "{from} lists {id} as owned by {owner}, but it is registered by {registered:?}"
        );
    }
}

#[test]
fn the_thirteen_formerly_shared_ids_each_have_one_home() {
    let mut homes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for name in CATALOGS {
        for file in files(name) {
            for e in &file.entries {
                for id in &e.ids {
                    if let Some((known, _)) = FORMERLY_SHARED.iter().find(|(k, _)| k == id) {
                        if e.owner_for(id).is_none() {
                            homes.entry(known).or_default().push(file.catalog.clone());
                        }
                    }
                }
            }
        }
    }
    for (id, owner) in FORMERLY_SHARED {
        assert_eq!(homes.get(id), Some(&vec![owner.to_owned()]), "{id}");
    }
}
